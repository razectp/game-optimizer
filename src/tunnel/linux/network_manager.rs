//! NetworkManager exclusion for the WireGuard interface created by the helper.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::tools::run;

#[derive(Debug)]
pub(super) struct NetworkManagerExclusion(PathBuf);

impl NetworkManagerExclusion {
    pub(super) fn install(interface: &str) -> Result<Option<Self>, String> {
        if run(
            "systemctl",
            &["is-active", "--quiet", "NetworkManager.service"],
        )
        .is_err()
        {
            return Ok(None);
        }

        let base = Path::new("/run/NetworkManager");
        let directory = base.join("conf.d");
        let trusted_directory = |path: &Path| {
            fs::symlink_metadata(path).is_ok_and(|metadata| {
                metadata.is_dir() && metadata.uid() == 0 && metadata.mode() & 0o022 == 0
            })
        };
        if !trusted_directory(base) {
            return Err("Diretório de execução do NetworkManager indisponível.".into());
        }
        if let Err(err) = fs::create_dir(&directory) {
            if err.kind() != io::ErrorKind::AlreadyExists {
                return Err(format!("Falha ao preparar o NetworkManager: {err}"));
            }
        }
        if !trusted_directory(&directory) {
            return Err("Diretório de configuração do NetworkManager inválido.".into());
        }

        let id = std::process::id();
        let path = directory.join(format!("90-game-optimizer-{interface}-{id}.conf"));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|err| format!("Falha ao isolar a interface do NetworkManager: {err}"))?;
        let exclusion = Self(path);
        write!(
            file,
            "[device-game-optimizer-{id}]\nmatch-device=interface-name:={interface}\nmanaged=0\n"
        )
        .map_err(|err| format!("Falha ao isolar a interface do NetworkManager: {err}"))?;
        drop(file);
        run("nmcli", &["--wait", "3", "general", "reload", "conf"])?;
        Ok(Some(exclusion))
    }
}

impl Drop for NetworkManagerExclusion {
    fn drop(&mut self) {
        if fs::remove_file(&self.0).is_ok() {
            let _ = run("nmcli", &["--wait", "3", "general", "reload", "conf"]);
        }
    }
}
