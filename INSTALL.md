# Install ShallNotExec

ShallNotExec helps you review repository settings that can start programs automatically. It checks Git execution settings before Git runs and shows workspace and AI agent instruction findings in VS Code. Install its components where you use them:

- **Git wrapper** checks Git configuration and hooks and blocks unapproved executable settings when Git runs through its link. Install it wherever Git runs.
- **VS Code extension** shows workspace and AI agent instruction findings and provides review commands. Those editor findings are advisory.

The current native binary supports Linux with genuine Git at `/usr/bin/git`.

## Linux machine

1. From a trusted checkout, with Git already installed, verify the included Linux x86-64 binary:

```sh
sha256sum -c dist/SHA256SUMS
```

2. Install the wrapper:

```sh
export PATH="$HOME/.local/bin:$PATH"
sh scripts/install.sh
hash -r
shallnotexec doctor
```

3. Install the VS Code extension with `code --install-extension shallnotexec.shallnotexec` or search the Extensions view for **ShallNotExec** by publisher **shallnotexec**.

4. Set VS Code user `git.path` to the absolute installed Git link, such as `/home/vscode/.local/bin/git`. Verify the path using the commands below.

To build the wrapper from source instead, run `cargo build --locked --release` and then `sh scripts/install.sh target/release/shallnotexec`.

The checksums protect against an accidental or altered download only when you obtained `SHA256SUMS` from a trusted source. Match the binary to the container or machine CPU architecture. This `dist/shallnotexec` build is Linux x86-64. Run either install route on a fresh installation because the installer refuses to replace an existing wrapper.

The installer checks for `/usr/bin/git`, refuses an existing wrapper, and creates `~/.local/bin/git` as a link to ShallNotExec. Verify the selected executable:

```sh
command -v git
readlink -f "$(command -v git)"
shallnotexec doctor
```

The first path should end in `.local/bin/git`; the second should end in `.local/bin/shallnotexec`. Set VS Code user `git.path` to the absolute path of that Git link. Install the published extension by searching for **ShallNotExec** by publisher **shallnotexec**, or run `code --install-extension shallnotexec.shallnotexec` in the intended VS Code host.

When the wrapper reports an unapproved executable setting, review and approve it in a terminal:

```sh
shallnotexec inspect /path/to/repository
shallnotexec approve /path/to/repository
```

To uninstall, run `sh scripts/install.sh uninstall` and remove the `git.path` user setting. Existing approvals remain under `~/.config/shallnotexec`.

## Docker image

Install genuine Git first, then copy the native wrapper into the image. Verify `dist/SHA256SUMS` in the trusted checkout before copying `dist/shallnotexec` into the Docker build context. This example assumes the verified binary is in the build context as `shallnotexec`:

```dockerfile
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends git ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --chmod=0755 shallnotexec /usr/local/bin/shallnotexec
RUN test "$(command -v git)" = /usr/bin/git \
    && ln -s shallnotexec /usr/local/bin/git
ENV PATH="/usr/local/bin:${PATH}"
```

Build the native binary for the container's CPU architecture. The target image needs no Rust or Node.js. If `/usr/local/bin/git` already exists, inspect it before replacing anything. In a container without a shell, set the Git path explicitly in the calling tool.

For non-root users, ensure their home directory is writable so the wrapper can create `~/.config/shallnotexec` with private permissions. Mount that directory as a volume if approvals must survive container recreation. Confirm routing inside the running container with the three verification commands above.

## Dev Containers

Add the same `COPY`, `RUN`, and `ENV` lines to your Dockerfile **after Git is installed** and **before the final non-root `USER` instruction**. This installs the wrapper during image creation, before workspace lifecycle commands. If your Docker build context excludes the binary, copy it into the context or build it in a preceding Docker stage.

In `devcontainer.json`, add a user setting under `customizations.vscode.settings`:

```jsonc
"git.path": "/usr/local/bin/git"
```

Keep existing lifecycle commands and settings. Rebuild the container, install `shallnotexec.shallnotexec` in the **Dev Container** extension host, then run `command -v git`, `readlink -f "$(command -v git)"`, and `shallnotexec doctor` in its terminal. Some setups use a different install prefix. Adjust `git.path` to the actual link and verify it resolves to the wrapper.

The native wrapper governs Git calls routed through its path. Dockerfile build instructions and host-side Dev Container initialization execute before container-side protection. See [SECURITY.md](SECURITY.md) for the boundaries.
