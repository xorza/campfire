use bevy_ecs::component::Component;

/// The work a standing order holds a unit at: the capability that runs the order's loop writes
/// it, so what reads whether a unit is idle reads this, not that capability's state. A walker
/// moves aside no unit at its station, as Zero Hour tells no busy unit to move out of the way
/// (04-capabilities/navigation.md, An idle friend steps aside), and the idle scan takes no unit
/// at work, as Zero Hour's dozer and worker scan only while their AI is idle
/// (04-capabilities/control.md, A unit at work does not scan). Derived, never state, and a
/// server's alone, as only a server moves a unit aside and scans.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AtWork {
    /// No standing order holds it.
    #[default]
    Free,
    /// A gather or a dock order, whose loop walks it between its steps.
    Errand,
    /// A build or a repair order, which holds it at its work.
    Station,
}

impl AtWork {
    /// Whether a standing order holds it.
    pub const fn ordered(self) -> bool {
        !matches!(self, Self::Free)
    }

    /// Whether its order holds it at its station.
    pub const fn stationed(self) -> bool {
        matches!(self, Self::Station)
    }
}
