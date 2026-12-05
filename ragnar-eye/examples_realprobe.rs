// probe every real file in the user's download directory
fn main() {
    let dir = "/home/liera/Bilder/formate";
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap()
        .filter_map(|e| e.ok()).map(|e| e.path()).collect();
    entries.sort();
    println!("{:<44} {}", "DATEI", "ERGEBNIS");
    for p in entries {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let name = if name.len() > 42 { format!("{}…", &name[..41]) } else { name };
        let ps = p.to_string_lossy().to_string();
        let r = std::panic::catch_unwind(move || ragnar_eye::decode::decode(&ps));
        let out = match r {
            Ok(Ok(d)) => format!("OK {}x{}", d.width, d.height),
            Ok(Err(e)) => format!("FEHLER: {}", &e[..e.len().min(50)]),
            Err(_) => "PANIK".to_string(),
        };
        println!("{:<44} {}", name, out);
    }
}
