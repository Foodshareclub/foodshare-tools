//! The shared key helper, used by every method of `FakeGitHub`.

pub(crate) type Key = (String, u32);

impl crate::fakes::github::FakeGitHub {
    pub(crate) fn key(&self, repo: &str, number: u32) -> Key {
        (repo.to_string(), number)
    }
}
