//! Native, inert provider fixture for resume integration tests. No providers,
//! credentials, hooks or network: print argv/cwd, then wait to be killed.
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    println!("FAKE-RESUME {}", args.join(" "));
    println!("FAKE-ARGS=[{}]", args.join(" "));
    println!("FAKE-CWD={}", std::env::current_dir().unwrap().display());
    std::io::stdout().flush().unwrap();
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
