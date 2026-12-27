//! NC programs written and read again: posted, resumed part way, compared
//! with another, and told whether what is on disk is still what the job makes.

pub mod compare;
pub mod fingerprint;
pub mod on_disk;
pub(crate) mod post;
pub(crate) mod resume;
