let mut b = match owned_build(&build, &nn_sessionid) { Ok(b) => b, Err(e) => return reply_err(&e) };
let mut hs: Vec<String> = Vec::new();
if let Data::DArray(_) = hashes {
    for x in hashes.array().objects() { if let Data::DString(s) = x { hs.push(s.trim().to_ascii_lowercase()); } }
} else { return reply_err("hashes is a list of SHA-256 hex strings."); }
add_hashes(&mut b, &hs);
if let Err(e) = save_build(&b) { return reply_err(&e); }
let mut o = DataObject::new();
o.put_string("status", "ok");
o.put_int("count", hashes_of(&b).len() as i64);
o
