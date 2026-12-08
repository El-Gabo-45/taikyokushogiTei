use super::{JumpDelta, SlideDir};
use crate::types::{E, HookType, Movement, N, NE, NW, S, SE, SW, W};

struct MovementLists {
    slide: Vec<SlideDir>,
    step: Vec<SlideDir>,
    lion: Vec<JumpDelta>,
}

impl MovementLists {
    fn new() -> Self {
        let slide: Vec<SlideDir> = (0..8).map(|d| (d as u8, 0)).collect();
        let step: Vec<SlideDir> = (0..8).map(|d| (d as u8, 1)).collect();
        let mut lion = Vec::new();
        for dr in -2i8..=2 {
            for dc in -2i8..=2 {
                if (dr != 0 || dc != 0) && (dr.abs() > 1 || dc.abs() > 1) {
                    lion.push((dr, dc));
                }
            }
        }
        Self { slide, step, lion }
    }
}

fn manual_movement_p1(abbrev: &str, _lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "HM" => Some(Movement {
            slides: vec![(N as u8, 0), (E as u8, 0), (S as u8, 0), (W as u8, 0)],
            jumps: vec![],
            hook: Some(HookType::Orthogonal),
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "LO" => Some(Movement {
            slides: vec![(NE as u8, 0), (SE as u8, 0), (SW as u8, 0), (NW as u8, 0)],
            jumps: vec![],
            hook: Some(HookType::Diagonal),
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        _ => None,
    }
}

fn manual_movement_p2(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "CA" => Some(Movement {
            slides: vec![
                (N as u8, 1),
                (E as u8, 1),
                (S as u8, 1),
                (W as u8, 1),
                (NE as u8, 0),
                (SE as u8, 0),
                (SW as u8, 0),
                (NW as u8, 0),
            ],
            jumps: vec![],
            hook: Some(HookType::Diagonal),
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "PC" => Some(Movement {
            slides: vec![(SE as u8, 2), (SW as u8, 2), (NE as u8, 0), (NW as u8, 0)],
            jumps: vec![],
            hook: Some(HookType::Diagonal),
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "LN" => Some(Movement {
            slides: lists.step.clone(),
            jumps: lists.lion.clone(),
            hook: None,
            area: 2,
            range_capture: vec![],
            igui: true,
        }),

        _ => None,
    }
}

fn manual_movement_p3(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "LI" => Some(Movement {
            slides: {
                let mut s = vec![(N as u8, 1), (E as u8, 1), (S as u8, 1), (W as u8, 1)];
                s.extend([(NE as u8, 0), (SE as u8, 0), (SW as u8, 0), (NW as u8, 0)]);
                s
            },
            jumps: lists.lion.clone(),
            hook: None,
            area: 2,
            range_capture: vec![],
            igui: true,
        }),
        "+FFI" => Some(Movement {
            slides: (0..8).map(|d| (d as u8, 3)).collect(),
            jumps: lists.lion.clone(),
            hook: None,
            area: 2,
            range_capture: vec![],
            igui: true,
        }),
        "+BSP" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: lists.lion.clone(),
            hook: None,
            area: 2,
            range_capture: vec![],
            igui: true,
        }),
        _ => None,
    }
}

fn manual_movement_p4(abbrev: &str, _lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "GG" => Some(Movement {
            slides: vec![],
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: (0..8).map(|d| d as u8).collect(),
            igui: false,
        }),
        "VG" => Some(Movement {
            slides: vec![],
            jumps: vec![(-2, 0), (0, 2), (2, 0), (0, -2)],
            hook: None,
            area: 0,
            range_capture: vec![NE as u8, SE as u8, SW as u8, NW as u8],
            igui: false,
        }),
        "RO" => Some(Movement {
            slides: vec![],
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![N as u8, E as u8, S as u8, W as u8],
            igui: false,
        }),

        _ => None,
    }
}

fn manual_movement_p5(abbrev: &str, _lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "BG" => Some(Movement {
            slides: vec![],
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![NE as u8, SE as u8, SW as u8, NW as u8],
            igui: false,
        }),
        "VD" => Some(Movement {
            slides: vec![(N as u8, 2), (E as u8, 2), (S as u8, 2), (W as u8, 2)],
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![NE as u8, SE as u8, SW as u8, NW as u8],
            igui: false,
        }),
        _ => None,
    }
}

fn manual_movement_p6(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "+FCR" => Some(Movement {
            slides: vec![(SE as u8, 2), (SW as u8, 2), (NE as u8, 3), (NW as u8, 3)],
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![N as u8, E as u8, S as u8, W as u8],
            igui: false,
        }),
        "BA" => Some(Movement {
            slides: {
                let mut s = lists.step.clone();
                s.push((NE as u8, 0));
                s.push((SW as u8, 0));
                s
            },
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "HR" => Some(Movement {
            slides: vec![(S as u8, 1), (N as u8, 0), (NE as u8, 0), (NW as u8, 0)],
            jumps: vec![(2, 2), (2, -2)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),

        _ => None,
    }
}

fn manual_movement_p7(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "FC" => Some(Movement {
            slides: vec![(S as u8, 1), (SE as u8, 1), (SW as u8, 1)],
            jumps: vec![(-3, 0), (0, 3), (0, -3), (-3, 3), (-3, -3)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "EL" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: vec![(-2, 2), (-2, -2)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "HF" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: vec![(-2, 0)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        _ => None,
    }
}

fn manual_movement_p8(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "FE" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: vec![
                (-2, 0),
                (0, 2),
                (2, 0),
                (0, -2),
                (-2, 2),
                (2, 2),
                (2, -2),
                (-2, -2),
                (-3, 0),
                (0, 3),
                (3, 0),
                (0, -3),
                (-3, 3),
                (3, 3),
                (3, -3),
                (-3, -3),
            ],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: true,
        }),
        "WO" => Some(Movement {
            slides: {
                let mut s: Vec<SlideDir> =
                    vec![(N as u8, 2), (E as u8, 2), (S as u8, 2), (W as u8, 2)];
                s.extend([(NE as u8, 0), (SE as u8, 0), (SW as u8, 0), (NW as u8, 0)]);
                s
            },
            jumps: vec![(-3, 3), (3, 3), (3, -3), (-3, -3)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "TF" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: vec![
                (-2, 0),
                (0, 2),
                (2, 0),
                (0, -2),
                (-2, 2),
                (2, 2),
                (2, -2),
                (-2, -2),
                (-3, 0),
                (0, 3),
                (3, 0),
                (0, -3),
            ],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),

        _ => None,
    }
}

fn manual_movement_p9(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "DG" => Some(Movement {
            slides: {
                let mut s: Vec<SlideDir> = vec![
                    (N as u8, 0),
                    (E as u8, 0),
                    (S as u8, 0),
                    (W as u8, 0),
                    (NE as u8, 0),
                    (NW as u8, 0),
                ];
                s.push((SE as u8, 3));
                s.push((SW as u8, 3));
                s
            },
            jumps: vec![(-3, 0), (0, 3), (3, 0), (0, -3), (-3, 3), (-3, -3)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "LD" | "+KTE" | "+MCR" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: vec![
                (-3, 0),
                (0, 3),
                (3, 0),
                (0, -3),
                (-3, 3),
                (3, 3),
                (3, -3),
                (-3, -3),
            ],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        _ => None,
    }
}

fn manual_movement_p10(abbrev: &str, _lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "GS" => Some(Movement {
            slides: {
                let mut s: Vec<SlideDir> =
                    vec![(N as u8, 0), (E as u8, 0), (S as u8, 0), (W as u8, 0)];
                s.push((SE as u8, 2));
                s.push((SW as u8, 2));
                s
            },
            jumps: vec![(-2, 2), (-2, -2)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "MF" => Some(Movement {
            slides: {
                let mut s: Vec<SlideDir> = vec![
                    (N as u8, 0),
                    (E as u8, 0),
                    (S as u8, 0),
                    (W as u8, 0),
                    (NE as u8, 0),
                    (NW as u8, 0),
                ];
                s.push((SE as u8, 2));
                s.push((SW as u8, 2));
                s
            },
            jumps: vec![(-2, 0)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "ML" => Some(Movement {
            slides: {
                let mut s: Vec<SlideDir> = vec![
                    (N as u8, 0),
                    (E as u8, 0),
                    (S as u8, 0),
                    (W as u8, 0),
                    (NE as u8, 0),
                    (NW as u8, 0),
                    (SW as u8, 0),
                ];
                s.push((SE as u8, 2));
                s
            },
            jumps: vec![(-2, -2)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),

        _ => None,
    }
}

fn manual_movement_p11(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "MR" => Some(Movement {
            slides: {
                let mut s: Vec<SlideDir> = vec![
                    (N as u8, 0),
                    (E as u8, 0),
                    (S as u8, 0),
                    (W as u8, 0),
                    (NE as u8, 0),
                    (NW as u8, 0),
                    (SE as u8, 0),
                ];
                s.push((SW as u8, 2));
                s
            },
            jumps: vec![(-2, 2)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "GT" | "LL" => Some(Movement {
            slides: {
                let mut s = lists.slide.clone();
                s.push((E as u8, 2));
                s.push((W as u8, 2));
                s
            },
            jumps: vec![(-2, 0), (2, 0)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "KM" => Some(Movement {
            slides: vec![
                (N as u8, 0),
                (S as u8, 0),
                (NE as u8, 0),
                (NW as u8, 0),
                (SE as u8, 0),
                (SW as u8, 0),
                (E as u8, 3),
                (W as u8, 3),
            ],
            jumps: vec![(-3, 0), (3, 0)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        _ => None,
    }
}

fn manual_movement_p12(abbrev: &str, _lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "PM" => Some(Movement {
            slides: vec![
                (N as u8, 0),
                (S as u8, 0),
                (NE as u8, 0),
                (NW as u8, 0),
                (SE as u8, 0),
                (SW as u8, 0),
                (E as u8, 3),
                (W as u8, 3),
            ],
            jumps: vec![(-3, 3), (-3, -3)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "GM" => Some(Movement {
            slides: vec![
                (NE as u8, 0),
                (NW as u8, 0),
                (N as u8, 0),
                (S as u8, 0),
                (SE as u8, 5),
                (SW as u8, 5),
                (E as u8, 5),
                (W as u8, 5),
            ],
            jumps: vec![(-3, 3), (-3, -3), (-3, 0)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "MT" => Some(Movement {
            slides: vec![
                (N as u8, 0),
                (S as u8, 0),
                (NE as u8, 0),
                (NW as u8, 0),
                (E as u8, 3),
                (W as u8, 3),
                (SE as u8, 3),
                (SW as u8, 3),
            ],
            jumps: vec![(-2, 0), (2, 0), (-2, 2), (-2, -2)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),

        _ => None,
    }
}

fn manual_movement_p13(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "PE" => Some(Movement {
            slides: vec![
                (N as u8, 0),
                (S as u8, 0),
                (NE as u8, 0),
                (NW as u8, 0),
                (SE as u8, 5),
                (SW as u8, 5),
                (E as u8, 5),
                (W as u8, 5),
            ],
            jumps: vec![(-3, 3), (-3, -3)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "GO" => Some(Movement {
            slides: vec![(SE as u8, 3), (SW as u8, 3), (N as u8, 0), (S as u8, 0)],
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "+GEA" | "+GHK" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: if abbrev == "+GEA" {
                vec![(-2, 2), (-2, -2)]
            } else {
                vec![(-2, 0)]
            },
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        _ => None,
    }
}

fn manual_movement_p14(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "+HTK" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: vec![
                (-2, 0),
                (0, 2),
                (2, 0),
                (0, -2),
                (-2, 2),
                (2, 2),
                (2, -2),
                (-2, -2),
            ],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "+SPT" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: vec![(-3, 0), (0, 3), (3, 0), (0, -3)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "+TRT" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: vec![(-2, 0), (0, 2), (2, 0), (0, -2)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),

        _ => None,
    }
}

fn manual_movement_p15(abbrev: &str, lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "+GDE" => Some(Movement {
            slides: lists.slide.clone(),
            jumps: vec![(0, 3), (0, -3)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "+GEL" => Some(Movement {
            slides: {
                let mut s: Vec<SlideDir> = vec![(NE as u8, 3), (NW as u8, 3)];
                s.extend([(N as u8, 0), (E as u8, 0), (S as u8, 0), (W as u8, 0)]);
                s
            },
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "+ADR" => Some(Movement {
            slides: vec![
                (NE as u8, 0),
                (SE as u8, 0),
                (SW as u8, 0),
                (NW as u8, 0),
                (N as u8, 0),
                (S as u8, 0),
            ],
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        _ => None,
    }
}

fn manual_movement_p16(abbrev: &str, _lists: &MovementLists) -> Option<Movement> {
    match abbrev {
        "+HHO" => Some(Movement {
            slides: vec![(N as u8, 0)],
            jumps: vec![(-2, 1), (-2, -1), (2, 1), (2, -1)],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "+RDM" => Some(Movement {
            slides: vec![
                (N as u8, 3),
                (E as u8, 2),
                (W as u8, 2),
                (S as u8, 0),
                (SE as u8, 2),
                (SW as u8, 2),
            ],
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),
        "+FBI" => Some(Movement {
            slides: vec![
                (N as u8, 0),
                (E as u8, 0),
                (S as u8, 0),
                (W as u8, 0),
                (SE as u8, 3),
                (SW as u8, 3),
            ],
            jumps: vec![],
            hook: None,
            area: 0,
            range_capture: vec![],
            igui: false,
        }),

        _ => None,
    }
}

pub(super) fn manual_movement(abbrev: &str) -> Option<Movement> {
    let lists = MovementLists::new();
    manual_movement_p1(abbrev, &lists)
        .or_else(|| manual_movement_p2(abbrev, &lists))
        .or_else(|| manual_movement_p3(abbrev, &lists))
        .or_else(|| manual_movement_p4(abbrev, &lists))
        .or_else(|| manual_movement_p5(abbrev, &lists))
        .or_else(|| manual_movement_p6(abbrev, &lists))
        .or_else(|| manual_movement_p7(abbrev, &lists))
        .or_else(|| manual_movement_p8(abbrev, &lists))
        .or_else(|| manual_movement_p9(abbrev, &lists))
        .or_else(|| manual_movement_p10(abbrev, &lists))
        .or_else(|| manual_movement_p11(abbrev, &lists))
        .or_else(|| manual_movement_p12(abbrev, &lists))
        .or_else(|| manual_movement_p13(abbrev, &lists))
        .or_else(|| manual_movement_p14(abbrev, &lists))
        .or_else(|| manual_movement_p15(abbrev, &lists))
        .or_else(|| manual_movement_p16(abbrev, &lists))
}

// ============================================================
// Initialize the piece store
// ============================================================
