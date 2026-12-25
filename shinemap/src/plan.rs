use std::{ffi::OsString, path::PathBuf};

// Declaration order is execution order in RunShineMapCompiler (00433470).
#[derive(Debug, PartialEq, Eq)]
pub enum Pass {
    Bsp { only_objects: bool },
    Vis { fast: bool, no_sort: bool },
    Light { extra_wide: bool, no_trace: bool },
}

pub struct CompilePlan {
    pub map: PathBuf,
    pub passes: Vec<Pass>,
}

impl CompilePlan {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self, String> {
        let mut passes = Vec::new();
        let mut map = None;
        for arg in args {
            if map.is_some() {
                return Err("expected exactly one map argument at the end".into());
            }
            let token = arg.to_ascii_lowercase();
            let pass = match token.to_str() {
                Some("+bsp") => Pass::Bsp {
                    only_objects: false,
                },
                Some("+vis") => Pass::Vis {
                    fast: false,
                    no_sort: false,
                },
                Some("+light") => Pass::Light {
                    extra_wide: false,
                    no_trace: false,
                },
                Some("") => return Err("empty map name".into()),
                Some(s) if s.starts_with('+') => return Err(format!("unknown stage: {s}")),
                Some(s) if s.starts_with('-') => {
                    match (passes.last_mut(), s) {
                        (Some(Pass::Bsp { only_objects }), "-onlyobjs") => *only_objects = true,
                        (Some(Pass::Vis { fast, .. }), "-fast") => *fast = true,
                        (Some(Pass::Vis { no_sort, .. }), "-nosort") => *no_sort = true,
                        (Some(Pass::Light { extra_wide, .. }), "-extrawide") => *extra_wide = true,
                        (Some(Pass::Light { no_trace, .. }), "-notrace") => *no_trace = true,
                        _ => return Err(format!("unsupported or misplaced option: {s}")),
                    }
                    continue;
                }
                _ => {
                    map = Some(PathBuf::from(arg));
                    continue;
                }
            };
            if passes
                .iter()
                .any(|p| std::mem::discriminant(p) == std::mem::discriminant(&pass))
            {
                return Err(format!("duplicate stage: {}", arg.to_string_lossy()));
            }
            passes.push(pass);
        }
        if passes.is_empty() {
            return Err("select at least one of +bsp, +vis, +light".into());
        }
        passes.sort_by_key(|pass| match pass {
            Pass::Bsp { .. } => 0,
            Pass::Vis { .. } => 1,
            Pass::Light { .. } => 2,
        });
        Ok(Self {
            map: map.ok_or("missing map name or path")?,
            passes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_order_and_options() {
        let plan = CompilePlan::parse(
            [
                "+LIGHT",
                "-extrawide",
                "-notrace",
                "+vis",
                "-FAST",
                "-nosort",
                "+bsp",
                "-onlyobjs",
                "Maps/Test Room.map",
            ]
            .map(OsString::from),
        )
        .unwrap();
        assert_eq!(plan.map, PathBuf::from("Maps/Test Room.map"));
        assert_eq!(
            plan.passes,
            [
                Pass::Bsp { only_objects: true },
                Pass::Vis {
                    fast: true,
                    no_sort: true
                },
                Pass::Light {
                    extra_wide: true,
                    no_trace: true
                },
            ]
        );
    }

    #[test]
    fn standalone_vis_does_not_schedule_bsp() {
        let plan = CompilePlan::parse(["+vis", "enter"].map(OsString::from)).unwrap();
        assert_eq!(
            plan.passes,
            [Pass::Vis {
                fast: false,
                no_sort: false
            }]
        );
    }

    #[test]
    fn rejects_invalid_commands() {
        for args in [
            "",
            "map",
            "+bsp",
            "+vis -onlyobjs map",
            "+bad map",
            "+bsp +BSP map",
            "+light map extra",
            "-fast +vis map",
        ] {
            assert!(
                CompilePlan::parse(args.split_whitespace().map(OsString::from)).is_err(),
                "{args}"
            );
        }
    }
}
