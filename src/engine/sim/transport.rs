//! Transport trait and deterministic fault-injecting in-memory network simulator.
//!
//! Keeps native QUIC/UDP and browser WebTransport/WebRTC adapters outside the simulation.

use std::collections::VecDeque;

use crate::engine::sim::rng::SimRng;

/// Minimal non-blocking datagram/message boundary between simulation and transport.
pub trait MessageTransport {
    fn send(&mut self, bytes: Vec<u8>) -> Result<(), String>;
    fn recv(&mut self) -> Option<Vec<u8>>;
}

/// Fault injection parameters applied to each sent packet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaultProfile {
    pub drop_rate: f32,
    pub duplicate_rate: f32,
    pub reorder_rate: f32,
    pub min_delay_ticks: u64,
    pub max_delay_ticks: u64,
}

impl Default for FaultProfile {
    fn default() -> Self {
        Self::clean()
    }
}

impl FaultProfile {
    pub const fn clean() -> Self {
        Self {
            drop_rate: 0.0,
            duplicate_rate: 0.0,
            reorder_rate: 0.0,
            min_delay_ticks: 0,
            max_delay_ticks: 0,
        }
    }

    pub const fn lossy() -> Self {
        Self {
            drop_rate: 0.20,
            duplicate_rate: 0.25,
            reorder_rate: 0.30,
            min_delay_ticks: 1,
            max_delay_ticks: 4,
        }
    }
}

/// Counters tracking fault injection and delivery behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransportStats {
    pub sent: u64,
    pub dropped: u64,
    pub duplicated: u64,
    pub reordered: u64,
    pub delivered: u64,
}

#[derive(Clone, Debug)]
struct InFlightPacket {
    send_seq: u64,
    deliver_at_tick: u64,
    bytes: Vec<u8>,
}

/// Deterministic one-way message channel with drop, delay, duplicate, and reorder faults.
pub struct SimulatedChannel {
    pub profile: FaultProfile,
    pub stats: TransportStats,
    rng: SimRng,
    tick: u64,
    next_send_seq: u64,
    highest_delivered_seq: Option<u64>,
    in_flight: Vec<InFlightPacket>,
    ready: VecDeque<Vec<u8>>,
}

impl SimulatedChannel {
    pub fn new(profile: FaultProfile, seed: u32) -> Self {
        Self {
            profile,
            stats: TransportStats::default(),
            rng: SimRng::new(seed),
            tick: 0,
            next_send_seq: 0,
            highest_delivered_seq: None,
            in_flight: Vec::new(),
            ready: VecDeque::new(),
        }
    }

    fn random_delay(&mut self) -> u64 {
        let lo = self.profile.min_delay_ticks;
        let hi = self.profile.max_delay_ticks.max(lo);
        if hi == lo {
            return lo;
        }
        lo + (self.rng.next_u32() as u64 % (hi - lo + 1))
    }

    pub fn send(&mut self, bytes: Vec<u8>) {
        self.stats.sent += 1;
        let seq = self.next_send_seq;
        self.next_send_seq += 1;

        if self.profile.drop_rate > 0.0 && self.rng.unit_f32() < self.profile.drop_rate {
            self.stats.dropped += 1;
            return;
        }

        let mut delay = self.random_delay();
        if self.profile.reorder_rate > 0.0 && self.rng.unit_f32() < self.profile.reorder_rate {
            delay += 1 + (self.rng.next_u32() as u64 % 3);
        }

        self.in_flight.push(InFlightPacket {
            send_seq: seq,
            deliver_at_tick: self.tick + delay,
            bytes: bytes.clone(),
        });

        if self.profile.duplicate_rate > 0.0
            && self.rng.unit_f32() < self.profile.duplicate_rate
        {
            self.stats.duplicated += 1;
            let dup_delay = delay + (self.rng.next_u32() as u64 % 3);
            self.in_flight.push(InFlightPacket {
                send_seq: seq,
                deliver_at_tick: self.tick + dup_delay,
                bytes,
            });
        }
    }

    /// Advances virtual channel time by one tick and moves due packets to `ready`.
    pub fn advance_tick(&mut self) {
        self.tick += 1;
        let now = self.tick;
        let mut due = Vec::new();
        let mut remaining = Vec::with_capacity(self.in_flight.len());
        for pkt in self.in_flight.drain(..) {
            if pkt.deliver_at_tick <= now {
                due.push(pkt);
            } else {
                remaining.push(pkt);
            }
        }
        self.in_flight = remaining;
        // Sort due packets deterministically by (deliver_at_tick, reverse if reordered else send_seq).
        due.sort_by_key(|p| (p.deliver_at_tick, p.send_seq));
        for pkt in due {
            if let Some(hi) = self.highest_delivered_seq {
                if pkt.send_seq < hi {
                    self.stats.reordered += 1;
                }
                self.highest_delivered_seq = Some(hi.max(pkt.send_seq));
            } else {
                self.highest_delivered_seq = Some(pkt.send_seq);
            }
            self.stats.delivered += 1;
            self.ready.push_back(pkt.bytes);
        }
    }

    pub fn recv(&mut self) -> Option<Vec<u8>> {
        self.ready.pop_front()
    }

    pub fn drain_ready(&mut self) -> Vec<Vec<u8>> {
        self.ready.drain(..).collect()
    }

    pub fn pending_count(&self) -> usize {
        self.in_flight.len() + self.ready.len()
    }
}

/// Bidirectional deterministic mock network pair (`c2s` and `s2c`).
pub struct SimulatedNetwork {
    pub c2s: SimulatedChannel,
    pub s2c: SimulatedChannel,
}

impl SimulatedNetwork {
    pub fn new(profile: FaultProfile, seed: u32) -> Self {
        Self {
            c2s: SimulatedChannel::new(profile, seed ^ 0xA5A5_1234),
            s2c: SimulatedChannel::new(profile, seed ^ 0x5A5A_4321),
        }
    }

    pub fn set_profile(&mut self, profile: FaultProfile) {
        self.c2s.profile = profile;
        self.s2c.profile = profile;
    }

    pub fn advance_tick(&mut self) {
        self.c2s.advance_tick();
        self.s2c.advance_tick();
    }

    /// Borrows the client-side [`MessageTransport`] endpoint.
    pub fn client_endpoint(&mut self) -> Endpoint<'_> {
        Endpoint { tx: &mut self.c2s, rx: &mut self.s2c }
    }

    /// Borrows the server-side [`MessageTransport`] endpoint.
    pub fn server_endpoint(&mut self) -> Endpoint<'_> {
        Endpoint { tx: &mut self.s2c, rx: &mut self.c2s }
    }
}

/// Borrowed endpoint view implementing [`MessageTransport`] over a [`SimulatedNetwork`].
pub struct Endpoint<'a> {
    tx: &'a mut SimulatedChannel,
    rx: &'a mut SimulatedChannel,
}

impl MessageTransport for Endpoint<'_> {
    fn send(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.tx.send(bytes);
        Ok(())
    }

    fn recv(&mut self) -> Option<Vec<u8>> {
        self.rx.recv()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_channel_preserves_exact_order_and_count() {
        let mut net = SimulatedNetwork::new(FaultProfile::clean(), 42);
        for i in 0u8..10 {
            net.client_endpoint().send(vec![i]).unwrap();
        }
        net.advance_tick();
        let got: Vec<u8> = std::iter::from_fn(|| net.server_endpoint().recv())
            .map(|v| v[0])
            .collect();
        assert_eq!(got, (0u8..10).collect::<Vec<_>>());
        assert_eq!(net.c2s.stats.dropped, 0);
        assert_eq!(net.c2s.stats.duplicated, 0);
        assert_eq!(net.c2s.stats.reordered, 0);
        assert_eq!(net.c2s.stats.delivered, 10);
    }

    #[test]
    fn lossy_channel_deterministically_drops_duplicates_and_reorders() {
        let run = || {
            let mut ch = SimulatedChannel::new(FaultProfile::lossy(), 0x1234_5678);
            let mut out = Vec::new();
            for i in 0u8..80 {
                ch.send(vec![i]);
                ch.advance_tick();
                out.extend(ch.drain_ready().into_iter().map(|b| b[0]));
            }
            for _ in 0..16 {
                ch.advance_tick();
                out.extend(ch.drain_ready().into_iter().map(|b| b[0]));
            }
            (ch.stats, out)
        };
        let (stats1, out1) = run();
        let (stats2, out2) = run();
        assert_eq!(stats1, stats2);
        assert_eq!(out1, out2);
        assert!(stats1.dropped > 0);
        assert!(stats1.duplicated > 0);
        assert!(stats1.reordered > 0);
        assert!(stats1.delivered > 0);
    }
}
