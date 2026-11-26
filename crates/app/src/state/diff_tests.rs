use super::*;

/// Morticia M-1 on 9007389: the status cannot see a second edit to a modified file, so a
/// working or staged diff must not wait for `changed`; the byte hash is what stops the
/// needless re-layout.
#[test]
fn working_and_staged_diffs_reload_on_every_status_and_bytes_decide_the_rest() {
	assert!(wants_reload(&DiffSource::Working, false));
	assert!(wants_reload(&DiffSource::Staged, false));
	assert!(!wants_reload(&DiffSource::Commit("abc".into()), false));
	assert!(wants_reload(&DiffSource::Commit("abc".into()), true));
	let first = b"diff --git a/x b/x\n@@ -1 +1 @@\n-a\n+b\n";
	let second = b"diff --git a/x b/x\n@@ -1 +1 @@\n-a\n+c\n";
	assert_eq!(hash_bytes(first), hash_bytes(first));
	assert_ne!(
		hash_bytes(first),
		hash_bytes(second),
		"a second edit changes the hash"
	);
}
