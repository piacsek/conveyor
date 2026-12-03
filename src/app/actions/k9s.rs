#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct K9sTarget {
    pub env: String,
    pub context: String,
    pub namespace: String,
}
