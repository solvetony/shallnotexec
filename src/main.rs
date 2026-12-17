use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, IsTerminal, Read},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

fn read(p: &Path) -> Result<String> {
    let f = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(p)?;
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.nlink() == 1 && p.canonicalize()? == p,
        "unsafe file {p:?}"
    );
    let mut s = String::new();
    f.take(262145).read_to_string(&mut s)?;
    ensure!(s.len() <= 262144, "oversize {p:?}");
    Ok(s)
}
fn write(p: &Path, v: &Value) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
    serde_json::to_writer(&mut f, v)?;
    f.as_file().sync_all()?;
    f.persist(p)?;
    Ok(())
}
fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s))
}
fn inspect(start: &Path, home: &Path, dir: &Path, policy: &Value) -> Result<(Value, Vec<String>)> {
    let cwd = start.canonicalize()?;
    ensure!(cwd.is_dir());
    let mut root = cwd.as_path();
    for p in cwd.ancestors() {
        if p.join(".git").try_exists()? {
            root = p;
            break;
        }
        ensure!(
            !(p.join("HEAD").try_exists()? && p.join("objects").try_exists()?),
            "bare repository unsupported"
        );
    }
    ensure!(
        root != Path::new("/") && !dir.starts_with(root),
        "policy inside inspection root"
    );
    let git = root.join(".git");
    ensure!(!git.is_symlink(), "linked metadata");
    if git.try_exists()? {
        ensure!(
            git.is_dir() && git.canonicalize()? == git && !git.join("commondir").try_exists()?,
            "linked or redirected metadata unsupported"
        )
    }
    let xdg = env::var_os("XDG_CONFIG_HOME")
        .filter(|x| !x.is_empty())
        .map(PathBuf::from)
        .unwrap_or(home.join(".config"));
    let global_files = [
        PathBuf::from("/etc/gitconfig"),
        xdg.join("git/config"),
        home.join(".gitconfig"),
    ];
    let mut files = global_files.to_vec();
    files.extend([
        git.join("config"),
        git.join("config.worktree"),
        root.join(".gitmodules"),
        root.join(".gitattributes"),
        git.join("info/attributes"),
    ]);
    let hooks = git.join("hooks");
    ensure!(!hooks.is_symlink(), "linked hooks");
    if hooks.try_exists()? {
        ensure!(hooks.canonicalize()? == hooks);
        for e in fs::read_dir(&hooks)? {
            let p = e?.path();
            ensure!(!p.is_symlink(), "linked hook {p:?}");
            if p.metadata()?.mode() & 0o111 != 0 && p.extension() != Some("sample".as_ref()) {
                files.push(p);
                ensure!(files.len() <= 72)
            }
        }
    }
    files.sort();
    let mut records = vec![];
    let mut previews = vec![];
    let mut total = 0;
    let home_uid = home.metadata()?.uid();
    for p in files {
        ensure!(!p.is_symlink(), "linked file {p:?}");
        if !p.try_exists()? {
            continue;
        }
        let s = read(&p).with_context(|| format!("reading {p:?}"))?;
        total += s.len();
        ensure!(total <= 1048576);
        let hook = p.starts_with(&hooks);
        let mut reasons = vec![];
        if hook {
            reasons.push("executable hook".to_string())
        } else if p.ends_with(".gitattributes") || p.ends_with("info/attributes") {
            if s.lines().any(|l| {
                l.split_whitespace().any(|t| {
                    t.starts_with("filter=") || t.starts_with("diff=") || t.starts_with("merge=")
                })
            }) {
                reasons.push("driver selection".into())
            }
        } else {
            let cfg = gix_config::File::try_from(s.as_str())
                .map_err(|_| anyhow::anyhow!("invalid config {p:?}"))?;
            for sec in cfg.sections() {
                let section = sec.header().name().to_string().to_ascii_lowercase();
                let group = section.split('.').next().unwrap().to_owned();
                for key in sec.body().value_names() {
                    let k = key.to_string().to_ascii_lowercase();
                    let name = format!("{group}.{k}");
                    ensure!(
                        !matches!(group.as_str(), "include" | "includeif")
                            && !matches!(
                                name.as_str(),
                                "core.hookspath" | "core.worktree" | "core.attributesfile"
                            ),
                        "unsupported redirect {name} in {p:?}"
                    );
                    if matches!(
                        group.as_str(),
                        "alias"
                            | "pager"
                            | "filter"
                            | "difftool"
                            | "mergetool"
                            | "url"
                            | "gpg"
                            | "interactive"
                            | "browser"
                            | "man"
                            | "hook"
                            | "sendemail"
                            | "tar"
                            | "maintenance"
                    ) || matches!(
                        k.as_str(),
                        "command"
                            | "driver"
                            | "helper"
                            | "editor"
                            | "pager"
                            | "fsmonitor"
                            | "external"
                            | "textconv"
                            | "sshcommand"
                            | "askpass"
                            | "proxycommand"
                            | "gitproxy"
                            | "uploadpack"
                            | "receivepack"
                            | "vcs"
                            | "program"
                            | "update"
                            | "proxy"
                            | "alternaterefscommand"
                            | "submodule"
                            | "recurse"
                            | "automaintenance"
                            | "credentialstore"
                            | "sequenceeditor"
                            | "transport"
                            | "simpleipc"
                            | "editorcommand"
                            | "tool"
                            | "guitool"
                            | "formatpretty"
                            | "recursesubmodules"
                            | "process"
                            | "cmd"
                            | "shell"
                            | "smtpserver"
                            | "tocmd"
                    ) || (matches!(k.as_str(), "url" | "pushurl")
                        && sec.body().values(&k).iter().any(|v| {
                            let u = v.to_string();
                            u.contains("::")
                                || u.contains("://")
                                    && !["https://", "ssh://", "http://", "git://"]
                                        .iter()
                                        .any(|x| u.starts_with(x))
                        }))
                    {
                        reasons.push(name)
                    }
                }
            }
        }
        let trusted_global = global_files.contains(&p)
            && !p.starts_with(root)
            && p.ancestors().all(|part| {
                fs::symlink_metadata(part).is_ok_and(|m| {
                    !m.is_symlink()
                        && m.mode() & 0o022 == 0
                        && (m.uid() == 0 || (part.starts_with(home) && m.uid() == home_uid))
                })
            });
        if !trusted_global && !reasons.is_empty() {
            previews.push(format!("{p:?} {reasons:?}\n{s:?}"))
        }
        records.push(
            json!({"path":p,"sha256":hash(&s),"reasons":reasons,"trustedGlobal":trusted_global}),
        );
    }
    let snapshot = json!({"repository":root,"category":"git","scope":"execution","policy":policy,"files":records});
    let id = hash(&snapshot.to_string());
    let path = dir.join(&id);
    let approved = if path.try_exists()? {
        let a: Value = serde_json::from_str(&read(&path)?)?;
        a["snapshot"] == snapshot
    } else {
        false
    };
    Ok((
        json!({"id":id,"snapshot":snapshot,"approved":approved,"required":!previews.is_empty()&&!approved}),
        previews,
    ))
}
fn context(args: &[String]) -> Result<PathBuf> {
    for (k, _) in env::vars_os() {
        let key = k.to_string_lossy();
        ensure!(
            !key.starts_with("GIT_CONFIG")
                && !matches!(
                    &*key,
                    "GIT_DIR"
                        | "GIT_COMMON_DIR"
                        | "GIT_WORK_TREE"
                        | "GIT_EXEC_PATH"
                        | "GIT_EXTERNAL_DIFF"
                        | "GIT_SSH_COMMAND"
                        | "GIT_ATTR_SOURCE"
                ),
            "unsupported environment {key}"
        );
    }
    let mut cwd = env::current_dir()?;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !a.starts_with('-') {
            break;
        }
        if let Some(c) = a.strip_prefix("-C") {
            cwd = cwd
                .join(if c.is_empty() {
                    it.next().context("missing path")?
                } else {
                    c
                })
                .canonicalize()?
        } else if a == "-c" {
            let v = it.next().context("missing override")?;
            ensure!(
                matches!(
                    v.split('=').next(),
                    Some(
                        "user.useConfigOnly"
                            | "color.ui"
                            | "core.quotepath"
                            | "core.precomposeunicode"
                    )
                ),
                "unapproved override"
            )
        } else {
            ensure!(
                matches!(
                    a.as_str(),
                    "-v" | "--version"
                        | "--help"
                        | "-h"
                        | "-p"
                        | "-P"
                        | "--paginate"
                        | "--no-pager"
                        | "--no-optional-locks"
                        | "--literal-pathspecs"
                        | "--no-replace-objects"
                        | "--no-lazy-fetch"
                ),
                "unsupported global option"
            )
        }
    }
    Ok(cwd)
}
fn run() -> Result<()> {
    let mut args = env::args();
    let wrapper = Path::new(&args.next().unwrap()).ends_with("git");
    let a: Vec<_> = args.collect();
    let cmd = a.first().map(String::as_str).unwrap_or("status");
    if !wrapper && cmd == "version" {
        println!("{}", json!({"version":env!("CARGO_PKG_VERSION")}));
        return Ok(());
    }
    let home = PathBuf::from(env::var_os("HOME").context("HOME required")?).canonicalize()?;
    let dir = home.join(".config/shallnotexec");
    ensure!(
        !home.join(".config").is_symlink() && !dir.is_symlink(),
        "linked policy directory"
    );
    if !dir.try_exists()? {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?
    }
    ensure!(
        dir.canonicalize()? == dir && dir.metadata()?.mode() & 0o077 == 0,
        "require private configuration directory"
    );
    let admin = Path::new("/etc/shallnotexec/policy.json");
    let local = dir.join("policy.json");
    let policy: Value = serde_json::from_str(&if admin.try_exists()? {
        read(admin)?
    } else if local.try_exists()? {
        read(&local)?
    } else {
        include_str!("../policies/git.json").into()
    })?;
    ensure!(
        policy["version"] == 1
            && policy.as_object().unwrap().len() == 2
            && matches!(policy["mode"].as_str(), Some("audit" | "enforcement")),
        "invalid policy"
    );
    let real = Path::new("/usr/bin/git");
    let exe = env::current_exe()?;
    let m = real.metadata()?;
    let mut magic = [0; 4];
    fs::File::open(real)?.read_exact(&mut magic)?;
    ensure!(&magic == b"\x7fELF", "expected Linux system Git binary");
    ensure!(
        real.canonicalize()? == real
            && m.uid() == 0
            && m.mode() & 0o022 == 0
            && m.mode() & 0o111 != 0
            && m.is_file()
            && (m.dev(), m.ino()) != (exe.metadata()?.dev(), exe.metadata()?.ino()),
        "expected system Git"
    );
    if wrapper {
        let check = context(&a).and_then(|cwd| {
            let (r, _) = inspect(&cwd, &home, &dir, &policy)?;
            if r["required"] == true {
                bail!(
                    "approval required for {}. Run shallnotexec inspect there",
                    r["snapshot"]["repository"].as_str().unwrap_or("<unknown>")
                )
            }
            Ok(())
        });
        if policy["mode"] == "audit" {
            eprintln!("[ShallNotExec] Audit only {check:?}")
        } else {
            check?
        }
        return Err(Command::new(real).args(a).exec().into());
    }
    let arg = a.get(1).map(String::as_str).unwrap_or("");
    let root = Path::new(if arg.is_empty() { "." } else { arg });
    let out = match cmd {
        "doctor" => {
            let selected = env::split_paths(&env::var_os("PATH").unwrap_or_default())
                .map(|d| d.join("git"))
                .find(|p| p.is_file());
            json!({"git":real,"selected":selected,"resolved":selected.as_ref().and_then(|p|p.canonicalize().ok()).as_ref()==Some(&exe),"policy":policy})
        }
        "policy" if matches!(arg, "show" | "validate") => policy,
        "inspect" | "status" | "approve" => {
            let (mut r, preview) = inspect(root, &home, &dir, &policy)?;
            if cmd == "approve" {
                ensure!(
                    io::stdin().is_terminal()
                        && io::stderr().is_terminal()
                        && r["required"] == true,
                    "interactive pending approval required"
                );
                eprintln!(
                    "{}\nThese files may execute arbitrary code and access your account. Type APPROVE to grant execution for {}",
                    preview.join("\n"),
                    r["snapshot"]["repository"].as_str().unwrap_or("<unknown>")
                );
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                ensure!(
                    line.trim() == "APPROVE" && inspect(root, &home, &dir, &policy)?.0 == r,
                    "cancelled or changed"
                );
                write(
                    &dir.join(r["id"].as_str().unwrap()),
                    &json!({"snapshot":r["snapshot"],"timestamp":SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs()}),
                )?;
                r = inspect(root, &home, &dir, &policy)?.0;
            }
            r
        }
        "approvals" => {
            let mut list = vec![];
            for e in fs::read_dir(&dir)? {
                let p = e?.path();
                let id = p.file_name().unwrap().to_string_lossy();
                if id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
                    if arg == "revoke" && a.get(2).map(String::as_str) == Some(&id) {
                        fs::remove_file(&p)?;
                        return Ok(());
                    }
                    list.push(
                        json!({"id":id,"approval":serde_json::from_str::<Value>(&read(&p)?)?}),
                    )
                }
            }
            ensure!(arg == "list", "expected list or revoke ID");
            json!(list)
        }
        _ => bail!("unknown command"),
    };
    println!("{out}");
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("[ShallNotExec] Execution blocked. {e:?}");
        std::process::exit(126)
    }
}
