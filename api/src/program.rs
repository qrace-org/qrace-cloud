// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The command line of the program `qrace-cloud`.

use std::ffi::OsString;
use std::io::stdout;
use std::path::{Path, PathBuf};

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use tokio::runtime::Runtime;
use tracing_subscriber::EnvFilter;

use crate::operator::{add_device, create_sign_in};
use crate::{Cloud, Config, TokenScope, create_token, write_openapi};

/// Shares quantum devices over the internet.
#[derive(Parser)]
#[command(name = "qrace-cloud", version)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

/// What the program does.
#[derive(Subcommand)]
enum Command {
    /// Start a cloud, and serve it until it is told to stop.
    #[command(after_help = "Example:\n  qrace-cloud start --config /etc/qrace-cloud/cloud.toml")]
    Start {
        /// The file that configures it.
        #[arg(long, default_value = "cloud.toml", env = "QRACE_CLOUD_CONFIG")]
        config: PathBuf,
    },
    /// Print a new token of a user. Its jobs take the time of the project that is theirs alone.
    ///
    /// It is for whoever runs the cloud, and needs no login. Someone whom the cloud does not know becomes a user, and may
    /// sign in later with a provider that has checked the same email.
    #[command(after_help = "Example:\n  qrace-cloud token ada@example.com --days 7")]
    Token {
        /// The email of the user.
        email: String,
        /// How long the token lives.
        #[arg(long, default_value_t = 30)]
        days: u32,
        /// Let it do all that its user may, such as to rule over the cloud for an administrator, and not run jobs alone.
        #[arg(long)]
        everything: bool,
        /// The file that configures the cloud.
        #[arg(long, default_value = "cloud.toml", env = "QRACE_CLOUD_CONFIG")]
        config: PathBuf,
    },
    /// Print an address that signs a browser in as a user, once and within five minutes.
    ///
    /// It is for trying the cloud's pages on one's own computer, without a provider to sign in with. It works only for a cloud
    /// that nothing but its own machine reaches. Someone whom the cloud does not know becomes a user.
    #[command(after_help = "Example:\n  qrace-cloud sign-in ada@example.com")]
    SignIn {
        /// The email of the user.
        email: String,
        /// The file that configures the cloud.
        #[arg(long, default_value = "cloud.toml", env = "QRACE_CLOUD_CONFIG")]
        config: PathBuf,
    },
    /// Add a chip, and print the command that connects its runner.
    ///
    /// Run that command on the computer beside the chip, once and within 30 minutes. The chip is there from then on. The cloud
    /// may be running.
    #[command(after_help = "Example:\n  qrace-cloud new-chip loke")]
    NewChip {
        /// The name of the chip, of a-z, A-Z, 0-9, - and _.
        name: String,
        /// The file that configures the cloud.
        #[arg(long, default_value = "cloud.toml", env = "QRACE_CLOUD_CONFIG")]
        config: PathBuf,
    },
    /// Print the OpenAPI description of the API.
    #[command(after_help = "Example:\n  qrace-cloud openapi > openapi.json")]
    Openapi,
    /// Print what lets a shell complete these commands as they are typed.
    #[command(after_help = "Example:\n  source <(qrace-cloud completions zsh)")]
    Completions {
        /// The shell they are for.
        shell: Shell,
    },
    /// Write the pages of the manual to a folder, for an installer to put in place.
    #[command(hide = true)]
    Manual {
        /// The folder, which must exist.
        folder: PathBuf,
    },
}

/// Does what a command line says, of which the first word is the program, and gives the status to exit with.
pub fn run(arguments: impl IntoIterator<Item = OsString>) -> u8 {
    let command = match Arguments::try_parse_from(arguments) {
        Ok(arguments) => arguments.command,
        Err(error) => {
            // It is the help too. If it cannot be printed, nobody reads it.
            let _ = error.print();
            return u8::try_from(error.exit_code()).unwrap_or(1);
        }
    };
    let done = Runtime::new()
        .map_err(Box::from)
        .and_then(|runtime| runtime.block_on(run_command(command)));
    match done {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}

/// Does what a command says.
async fn run_command(command: Command) -> Result<(), Box<dyn std::error::Error>> {
    match command {
        Command::Start { config } => start(&config).await,
        Command::Token {
            email,
            days,
            everything,
            config,
        } => {
            let scope = match everything {
                true => TokenScope::Everything,
                false => TokenScope::OwnProject,
            };
            print_token(&config, &email, scope, days).await
        }
        Command::SignIn { email, config } => {
            println!("{}", create_sign_in(&Config::read(&config)?, &email).await?);
            Ok(())
        }
        Command::NewChip { name, config } => {
            println!("{}", add_device(&Config::read(&config)?, &name).await?);
            Ok(())
        }
        Command::Openapi => {
            println!("{}", write_openapi());
            Ok(())
        }
        Command::Completions { shell } => {
            let mut arguments = Arguments::command();
            clap_complete::generate(shell, &mut arguments, "qrace-cloud", &mut stdout());
            Ok(())
        }
        Command::Manual { folder } => Ok(clap_mangen::generate_to(Arguments::command(), folder)?),
    }
}

/// Starts a cloud, and runs it until it is told to stop.
async fn start(config: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    let cloud = Cloud::start(Config::read(config)?).await?;
    cloud.serve(wait_for_stop_signal()).await?;
    Ok(())
}

/// Prints a new token of the user with an email, who is created if there is none.
async fn print_token(
    config: &Path,
    email: &str,
    scope: TokenScope,
    days: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    println!(
        "{}",
        create_token(&Config::read(config)?, email, scope, days).await?
    );
    Ok(())
}

/// Ends when the program is told to stop, by a service manager or from the keyboard.
async fn wait_for_stop_signal() {
    use tokio::signal::unix::{SignalKind, signal};

    let mut terminate =
        signal(SignalKind::terminate()).expect("a program may listen to its signals");
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}
