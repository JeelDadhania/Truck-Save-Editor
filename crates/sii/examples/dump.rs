//! Developer tool: print any .sii (text, binary or encrypted) as readable text.
//! cargo run -p sii --example dump -- path/to/game.sii > out.txt

fn main() {
    let path = std::env::args().nth(1).expect("usage: dump <file.sii>");
    let bytes = std::fs::read(&path).expect("cannot read file");
    match sii::read(&bytes) {
        Ok(s) => print!("{}", s.to_text()),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
