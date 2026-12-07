use sigmaos_hostnamectl::{
    kernel_hostname, kernel_release, read_machine_info, read_static_hostname, set_kernel_hostname,
    write_pretty_hostname, write_static_hostname, ChassisType, HostnameManager,
};
use std::path::PathBuf;
use std::process;

fn state_path() -> PathBuf {
    dirs::state_dir()
        .map(|p| p.join("sigmaos/hostname.json"))
        .unwrap_or_else(|| PathBuf::from("/var/lib/sigmaos/hostname.json"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <command> [args]", args[0]);
        eprintln!("Commands:");
        eprintln!("  status                  Show identity status");
        eprintln!("  hostname                Show effective hostname");
        eprintln!("  set-hostname <name>     Set static hostname");
        eprintln!("  set-pretty <name>       Set pretty hostname");
        eprintln!("  set-transient <name>    Set transient hostname");
        eprintln!("  set-chassis <type>      Set chassis (desktop|laptop|server|vm|...)");
        eprintln!("  set-os-version <ver>    Set OS version");
        eprintln!("  set-kernel <release>    Set kernel release");
        eprintln!("  lock | unlock            Lock/unlock hostname");
        eprintln!("  path                    Show state path");
        eprintln!("  system                  Show live system hostname state");
        eprintln!(
            "  apply                   Write identity to /etc/hostname + machine-info + kernel"
        );
        process::exit(1);
    }

    let mut mgr = HostnameManager::new(state_path())?;

    match args[1].as_str() {
        "status" => print!("{}", mgr.status()),
        "hostname" => println!("{}", mgr.identity.effective_hostname()),
        "set-hostname" => {
            if args.len() < 3 {
                eprintln!("Usage: {} set-hostname <name>", args[0]);
                process::exit(1);
            }
            mgr.set_hostname(&args[2])?;
            mgr.save()?;
            println!("Hostname set to {}", args[2]);
        }
        "set-pretty" => {
            if args.len() < 3 {
                eprintln!("Usage: {} set-pretty <name>", args[0]);
                process::exit(1);
            }
            mgr.set_pretty(Some(&args[2]));
            mgr.save()?;
            println!("Pretty hostname set");
        }
        "set-transient" => {
            if args.len() < 3 {
                eprintln!("Usage: {} set-transient <name>", args[0]);
                process::exit(1);
            }
            mgr.identity.set_transient_hostname(Some(args[2].clone()));
            mgr.save()?;
            println!("Transient hostname set");
        }
        "set-chassis" => {
            if args.len() < 3 {
                eprintln!("Usage: {} set-chassis <type>", args[0]);
                process::exit(1);
            }
            mgr.set_chassis(ChassisType::parse(&args[2]));
            mgr.save()?;
            println!("Chassis set to {}", args[2]);
        }
        "set-os-version" => {
            if args.len() < 3 {
                eprintln!("Usage: {} set-os-version <ver>", args[0]);
                process::exit(1);
            }
            mgr.set_os_version(&args[2]);
            mgr.save()?;
            println!("OS version set");
        }
        "set-kernel" => {
            if args.len() < 3 {
                eprintln!("Usage: {} set-kernel <release>", args[0]);
                process::exit(1);
            }
            mgr.set_kernel_release(&args[2]);
            mgr.save()?;
            println!("Kernel release set");
        }
        "lock" => {
            mgr.set_locked(true);
            mgr.save()?;
            println!("Locked");
        }
        "unlock" => {
            mgr.set_locked(false);
            mgr.save()?;
            println!("Unlocked");
        }
        "path" => println!("{}", state_path().display()),
        "system" => {
            match read_static_hostname() {
                Ok(h) => println!("Static:   {h}"),
                Err(e) => println!("Static:   <unreadable: {e}>"),
            }
            let mi = read_machine_info();
            match mi.get("PRETTY_HOSTNAME") {
                Some(p) => println!("Pretty:   {p}"),
                None => println!("Pretty:   <unset>"),
            }
            if let Some(c) = mi.get("CHASSIS") {
                println!("Chassis:  {c}");
            }
            println!("Kernel:   {}", kernel_hostname());
            println!("Release:  {}", kernel_release());
        }
        "apply" => {
            write_static_hostname(&mgr.identity.static_hostname)?;
            match &mgr.identity.pretty_hostname {
                Some(p) => write_pretty_hostname(Some(p))?,
                None => write_pretty_hostname(None)?,
            }
            println!("Wrote /etc/hostname and /etc/machine-info");
            match set_kernel_hostname(&mgr.identity.static_hostname) {
                Ok(()) => println!("Kernel hostname set (may require privileges)"),
                Err(e) => eprintln!("kernel hostname: {e} (continuing)"),
            }
        }
        _ => {
            eprintln!("Unknown command: {}", args[1]);
            process::exit(1);
        }
    }
    Ok(())
}
