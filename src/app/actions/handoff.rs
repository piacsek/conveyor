#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct K9sTarget {
    pub env: String,
    pub context: String,
    pub namespace: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TshTarget {
    pub env: String,
    pub teleport: crate::model::kubeconfig::Teleport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handoff {
    K9s(K9sTarget),
    TshLogin(TshTarget),
}

impl Handoff {
    pub fn program(&self) -> &'static str {
        match self {
            Self::K9s(_) => "k9s",
            Self::TshLogin(_) => "tsh",
        }
    }
}

pub(in crate::app) fn login_offer(row: &crate::model::deployed::Deployment) -> super::Offer {
    super::offer(
        'l',
        "log in to Teleport",
        row.teleport
            .as_ref()
            .map(|teleport| {
                super::Choice::HandOver(Handoff::TshLogin(TshTarget {
                    env: row.env.clone(),
                    teleport: teleport.clone(),
                }))
            })
            .ok_or_else(|| "not a Teleport context".to_string()),
    )
}
