let mut o = DataObject::new();
o.put_string("status", "ok");
o.put_array("tools", tool_defs());
let mut l = DataObject::new();
l.put_int("rounds_per_turn", MAX_ROUNDS);
l.put_int("writes_per_build", MAX_WRITES);
l.put_int("doc_max_bytes", DOC_MAX_BYTES as i64);
l.put_int("doc_timeout_secs", DOC_TIMEOUT_SECS as i64);
l.put_int("doc_max_redirects", DOC_MAX_REDIRECTS as i64);
l.put_int("doc_max_pages", DOC_MAX_PAGES);
o.put_object("limits", l);
o.put_string("token_rule", "runs of [A-Za-z0-9-_.~+/=] of 16+ characters, plus their pieces split at = / . + ~ of 16+; SHA-256 hex of each");
o
