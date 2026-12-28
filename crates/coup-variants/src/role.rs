/// Character printed on a Coup influence card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Role {
    Duke,
    Assassin,
    Captain,
    Ambassador,
    Contessa,
    Inquisitor,
}

impl Role {
    pub const STANDARD: [Role; 5] = [
        Role::Duke,
        Role::Assassin,
        Role::Captain,
        Role::Ambassador,
        Role::Contessa,
    ];

    pub const INQUISITOR: [Role; 5] = [
        Role::Duke,
        Role::Assassin,
        Role::Captain,
        Role::Inquisitor,
        Role::Contessa,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Role::Duke => "duke",
            Role::Assassin => "assassin",
            Role::Captain => "captain",
            Role::Ambassador => "ambassador",
            Role::Contessa => "contessa",
            Role::Inquisitor => "inquisitor",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "duke" => Some(Role::Duke),
            "assassin" => Some(Role::Assassin),
            "captain" => Some(Role::Captain),
            "ambassador" => Some(Role::Ambassador),
            "contessa" => Some(Role::Contessa),
            "inquisitor" => Some(Role::Inquisitor),
            _ => None,
        }
    }
}

/// Which five-role court is in play. Ambassador and Inquisitor never share a deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CourtRoles {
    Ambassador,
    Inquisitor,
}

impl CourtRoles {
    pub fn roles(self) -> &'static [Role; 5] {
        match self {
            CourtRoles::Ambassador => &Role::STANDARD,
            CourtRoles::Inquisitor => &Role::INQUISITOR,
        }
    }

    pub fn contains(self, role: Role) -> bool {
        self.roles().contains(&role)
    }

    pub fn exchange_role(self) -> Role {
        match self {
            CourtRoles::Ambassador => Role::Ambassador,
            CourtRoles::Inquisitor => Role::Inquisitor,
        }
    }

    pub fn steal_block_roles(self) -> &'static [Role] {
        match self {
            CourtRoles::Ambassador => &[Role::Captain, Role::Ambassador],
            CourtRoles::Inquisitor => &[Role::Captain, Role::Inquisitor],
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "ambassador" | "standard" => Some(CourtRoles::Ambassador),
            "inquisitor" => Some(CourtRoles::Inquisitor),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CourtRoles::Ambassador => "ambassador",
            CourtRoles::Inquisitor => "inquisitor",
        }
    }
}
