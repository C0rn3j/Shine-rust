//! A directed row may only depend on earlier rows in compiler sort order.
//! Keep a bounded set of suspended traversals so workers can use wait time.
use super::{Flow, FlowRows, Graph, Mask, checkpoint::Checkpoint};
use crate::Workers;
use std::sync::Mutex;

struct Paused {
    id: usize,
    dependency: usize,
    flow: Flow,
}

struct Queue<'a> {
    pending: std::slice::Iter<'a, usize>,
    paused: Vec<Paused>,
}

impl Graph {
    pub(super) fn schedule(
        &self,
        order: &[usize],
        rows: &FlowRows<'_>,
        passages: Option<&[Vec<Mask>]>,
        checkpoint: Option<&Checkpoint>,
        workers: Workers,
    ) -> Result<(), String> {
        let queue = Mutex::new(Queue {
            pending: order.iter(),
            paused: Vec::new(),
        });
        let limit = 8 * workers.count();
        workers.for_each(workers.count().min(order.len()), |_| {
            let run = || {
                loop {
                    // Any worker can resume the earliest ready traversal,
                    // even if its original worker is busy on a long row.
                    let mut jobs = queue.lock().unwrap();
                    let ready = jobs
                        .paused
                        .iter()
                        .position(|p| rows.exact[p.dependency].get().is_some());
                    let (id, mut flow) = if let Some(i) = ready {
                        let p = jobs.paused.remove(i);
                        drop(jobs);
                        (p.id, p.flow)
                    } else if jobs.paused.len() < limit
                        && let Some(&id) = jobs.pending.next()
                    {
                        drop(jobs);
                        if rows.exact[id].get().is_some() {
                            continue;
                        }
                        (id, self.start_flow(id, rows))
                    } else if let Some(first) = jobs.paused.first() {
                        // The earliest paused row depends on a running job:
                        // every lower rank has been claimed and none paused.
                        let dependency = first.dependency;
                        drop(jobs);
                        rows.exact[dependency].wait();
                        continue;
                    } else {
                        break;
                    };
                    let result = match self.flow(id, rows, passages, &mut flow) {
                        Ok(Some(dependency)) => {
                            let mut jobs = queue.lock().unwrap();
                            let i = jobs
                                .paused
                                .partition_point(|p| rows.rank[p.id] < rows.rank[id]);
                            jobs.paused.insert(
                                i,
                                Paused {
                                    id,
                                    dependency,
                                    flow,
                                },
                            );
                            continue;
                        }
                        Ok(None) => checkpoint
                            .map_or(Ok(()), |c| c.save(id, &flow.visible))
                            .map(|()| flow.visible),
                        Err(e) => Err(e),
                    };
                    let _ = rows.exact[id].set(result);
                }
            };
            if let Err(payload) = std::panic::catch_unwind(run) {
                // A panic can abandon more than one owned row.
                for slot in &rows.exact {
                    let _ = slot.set(Err("VIS worker panicked".into()));
                }
                std::panic::resume_unwind(payload);
            }
        })
    }
}

#[test]
fn scheduled_rows_match_serial_with_interleaved_checkpoint_entries() {
    use std::sync::OnceLock;
    // Both ends of the corridor feed the middle. Equal flood sizes interleave
    // the two directions in the sort, and a checkpoint may contain either.
    let mut text = String::from("PRT1 81 80\n");
    for i in 0..80 {
        let x = i * 32;
        let y = i % 3;
        text.push_str(&format!(
            "4 {i} {} ({x} {y} 0)({x} 8 0)({x} 8 8)({x} {y} 8)\n",
            i + 1
        ));
    }
    let graph = Graph::parse(&text, false).unwrap();
    let coarse: Vec<_> = graph.portals.iter().map(|p| graph.reachable(p)).collect();
    let order = super::order::by_flood_size(&graph.active_slots, &coarse);
    let mut rank = vec![0; order.len()];
    for (i, &id) in order.iter().enumerate() {
        rank[id] = i;
    }
    let empty = || FlowRows {
        coarse: &coarse,
        rank: rank.clone(),
        exact: (0..order.len()).map(|_| OnceLock::new()).collect(),
    };
    let serial = empty();
    graph
        .schedule(&order, &serial, None, None, Workers::default())
        .unwrap();
    for workers in [2, 8, 16] {
        let parallel = empty();
        for &id in order.iter().step_by(5) {
            assert!(
                parallel.exact[id]
                    .set(serial.exact[id].get().unwrap().clone())
                    .is_ok()
            );
        }
        graph
            .schedule(
                &order,
                &parallel,
                None,
                None,
                Workers::new(workers).unwrap(),
            )
            .unwrap();
        for (a, b) in serial.exact.iter().zip(parallel.exact) {
            assert_eq!(
                a.get().unwrap().as_ref().unwrap().0,
                b.into_inner().unwrap().unwrap().0
            );
        }
    }
}

#[test]
fn resume_after_clipping_preserves_the_path_and_visible_prefix() {
    use std::sync::OnceLock;
    for extended in [false, true] {
        let mut text = if extended {
            String::from("SPRT1 6 5 0\n")
        } else {
            String::from("PRT1 6 5\n")
        };
        for i in 0..5 {
            let x = i * 32;
            let hint = if extended { "0" } else { "" };
            text.push_str(&format!(
                "4 {i} {} {hint} ({x} 0 0)({x} 8 0)({x} 8 8)({x} 0 8)\n",
                i + 1
            ));
        }
        let graph = Graph::parse(&text, false).unwrap();
        let coarse: Vec<_> = graph.portals.iter().map(|p| graph.reachable(p)).collect();
        let id = graph.outgoing[0][0];
        let rows = FlowRows {
            coarse: &coarse,
            rank: (0..coarse.len())
                .map(|i| if i == id { coarse.len() } else { i })
                .collect(),
            exact: (0..coarse.len()).map(|_| OnceLock::new()).collect(),
        };
        let masks = extended.then(|| graph.passages(&coarse, Workers::default(), None).unwrap());
        let mut flow = graph.start_flow(id, &rows);
        for depth in 1..5 {
            let dep = graph
                .flow(id, &rows, masks.as_deref(), &mut flow)
                .unwrap()
                .unwrap();
            assert!(flow.clipped);
            assert_eq!(flow.depth, depth);
            assert_eq!(flow.visible.members().count(), depth - 1);
            assert_eq!(graph.portals[dep].to, depth + 1);
            assert!(rows.exact[dep].set(Ok(coarse[dep].clone())).is_ok());
        }
        assert_eq!(
            graph.flow(id, &rows, masks.as_deref(), &mut flow).unwrap(),
            None
        );
        assert_eq!(flow.visible.0, coarse[id].0);
    }
}
