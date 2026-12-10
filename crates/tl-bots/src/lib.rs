//! Bots in Slack, GitHub and Linear. Everything runs on this Mac: Slack over Socket Mode, GitHub through `gh`, Linear through its API.

mod book;
#[cfg(test)]
mod contract;
#[cfg(test)]
mod fake;
mod github;
mod http;
mod linear;
mod secrets;
mod slack;
mod time;

pub use book::FileBook;
pub use github::GithubBot;
pub use linear::LinearBot;
pub use slack::SlackBot;
