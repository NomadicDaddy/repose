//! What a commit says when its message file cannot be written.
#![allow(clippy::expect_used)]

use super::*;

#[test]
fn a_message_file_that_cannot_be_written_is_not_called_a_git_failure() {
	let gone = std::env::temp_dir()
		.join(format!("repose-no-such-folder-{}", std::process::id()))
		.join("message.txt");
	let error = write_message(&gone, "message").expect_err("the folder is missing");
	assert!(matches!(error, GitError::Refused(_)), "{error:?}");
	let said = error.to_string();
	assert!(
		said.starts_with("could not write the commit message file: "),
		"{said}"
	);
}
