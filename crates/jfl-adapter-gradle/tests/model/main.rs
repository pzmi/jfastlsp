//! The Gradle model as a whole: the port's contract, the script's goldens, hostile text, and the
//! script in the state directory. One binary, so that they share their support.

#[cfg(test)]
mod contract;
#[cfg(test)]
mod current;
#[cfg(test)]
mod goldens;
#[cfg(test)]
mod hostile;
#[cfg(test)]
mod script;
#[cfg(test)]
mod support;
#[cfg(test)]
mod worktrees;
