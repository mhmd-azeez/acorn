use std::io::Write;

fn main() {
    println!("hello from init\n");

    let _ = std::io::stdout().flush();

    unsafe { libc::reboot(libc::RB_POWER_OFF) };
}
