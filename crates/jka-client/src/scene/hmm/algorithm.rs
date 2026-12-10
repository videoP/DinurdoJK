/// HMM algorithm selected at map preparation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum HmmAlgorithm {
    #[default]
    Upstream = 0,
    Simplify = 1,
    Breaklines = 2,
    FeatureAligned = 3,
    RegularizedShapes = 4,
    PrimitivePrior = 5,
}

impl HmmAlgorithm {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "0" => Some(Self::Upstream),
            "1" => Some(Self::Simplify),
            "2" => Some(Self::Breaklines),
            "3" => Some(Self::FeatureAligned),
            "4" => Some(Self::RegularizedShapes),
            "5" => Some(Self::PrimitivePrior),
            _ => None,
        }
    }

    pub(crate) fn structural(self) -> bool {
        matches!(
            self,
            Self::FeatureAligned | Self::RegularizedShapes | Self::PrimitivePrior
        )
    }
}
