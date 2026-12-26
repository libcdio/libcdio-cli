// Copyright (C) 2026 Shiva Kiran Koninty <shiva@skran.xyz>
//
// This file is part of libcdio-cli.
//
// libcdio-cli is free software: you can redistribute it and/or
// modify it under the terms of the GNU General Public License as
// published by the Free Software Foundation, either version 3 of the
// License, or (at your option) any later version.
//
// libcdio-cli is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with libcdio-cli. If not, see <https://www.gnu.org/licenses/>.

use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use clap::Parser;
use libcdio_rs::{Iso, Udf};
use tracing_subscriber::EnvFilter;

use crate::cli::Cli;

mod cli;

fn main() -> Result<()> {
    let cli = Cli::parse();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();
    let image = cli.image;
    if !image.exists() {
        bail!("could not open input file at {}", image.display());
    }

    let output = if cli.destination.is_dir() {
        let source = PathBuf::from(&cli.source);
        let source_file = source.file_name().context("invalid source file name")?;
        cli.destination.join(source_file)
    } else {
        cli.destination
    };

    let iso_err = match Iso::new(image.clone()) {
        Ok(iso) => return iso9660_extract(&iso, cli.source, &output),
        Err(err) => err,
    };

    match Udf::new(image) {
        Ok(udf) => udf_extract(&udf, cli.source, &output),
        Err(udf_err) => bail!(
            "could not open file as ISO 9660 or UDF\n ISO error: {iso_err:?}\nUDF error: {udf_err:?}",
        ),
    }
}

/// Extract given file from a UDF image.
fn udf_extract(udf: &Udf, source: String, output: &Path) -> Result<()> {
    let entry = udf.entry(source)?;
    if entry.is_dir() {
        bail!("copying directories is currently not supported");
    }

    let mut output = File::create(output).context("could not create output file")?;
    io::copy(&mut entry.reader(), &mut output)?;

    Ok(())
}

/// Extract given file from an ISO 9660 image.
fn iso9660_extract(iso: &Iso, source: String, output: &Path) -> Result<()> {
    let entry = iso.entry(source)?;
    if entry.is_dir() {
        bail!("copying directories is currently not supported");
    }

    // Recreate Rock Ridge symbolic links as symbolic links.
    #[cfg(unix)]
    {
        if let Some(rock) = entry.rock_ridge()
            && let Some(target) = &rock.symlink_to
        {
            if output.symlink_metadata().is_ok_and(|m| !m.is_dir()) {
                std::fs::remove_file(output)
                    .with_context(|| format!("could not replace {}", output.display()))?;
            }
            std::os::unix::fs::symlink(target, output)
                .with_context(|| format!("could not create symlink at {}", output.display()))?;
            return Ok(());
        }
    }

    let mut output = File::create(output).context("could not create output file")?;
    io::copy(&mut entry.reader(), &mut output)?;

    // Restore the permission bits stored in the Rock Ridge attributes.
    // Only regular files for now; the setuid/setgid/sticky bits are not restored.
    #[cfg(unix)]
    {
        use std::{fs::Permissions, os::unix::fs::PermissionsExt};

        if let Some(rock) = entry.rock_ridge()
            && rock.mode.file_type().is_none_or(|t| t.is_regular_file())
        {
            output
                .set_permissions(Permissions::from_mode(rock.mode.mode() & 0o777))
                .context("could not set output file permissions")?;
        }
    }

    Ok(())
}
