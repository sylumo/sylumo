mod scaffold;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match scaffold::run(&args) {
        Ok(()) => {}
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    }
}
