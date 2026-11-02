# Cargo's home and target directory live in the build dir: reproducible and Flatpak friendly. A
# Devel build under flatpak-builder --ccache (make flatpak-build) puts them in
# /run/ccache instead, the directory flatpak-builder keeps between builds, so a rebuild compiles
# the workspace crates and not every dependency. The release profile never does.
cargo_cache_dir = meson.project_build_root()
if get_option('profile') == 'development' and fs.is_dir('/run/ccache')
    cargo_cache_dir = '/run/ccache/cargo'
endif
cargo_target_dir = cargo_cache_dir / 'cargo-target'
cargo_vars = {
    'CARGO_HOME': cargo_cache_dir / 'cargo-home',
    'CARGO_TARGET_DIR': cargo_target_dir,
    # Build-time constants read by src/config.rs through option_env!(); a plain cargo build falls
    # back to the Devel defaults written there.
    'APP_ID': application_id,
    'PROFILE': profile,
    'VERSION': version + version_suffix,
    'GETTEXT_PACKAGE': gettext_package,
    'LOCALEDIR': localedir,
    'LIBEXECDIR': libexecdir,
    'PKGDATADIR': pkgdatadir,
}
cargo_env = environment(cargo_vars)

# --locked everywhere: Cargo.lock is the pin, and a build that rewrote it would ship a dependency
# graph nobody reviewed.
cargo_options = [
    '--manifest-path',
    meson.project_source_root() / 'Cargo.toml',
    '--locked',
]

if get_option('profile') == 'default'
    cargo_options += ['--release']
    rust_target = 'release'
    message('Building in release mode')
else
    rust_target = 'debug'
    message('Building in debug mode')
endif

# The program that ends fio with the application (bench/src/guard.rs).
fio_guard = 'podokes-fio-guard'

custom_target(
    'cargo-build',
    build_by_default: true,
    # Meson cannot see Rust dependencies: always run cargo and let it decide.
    build_always_stale: true,
    output: [meson.project_name(), fio_guard],
    console: true,
    install: true,
    install_dir: [bindir, libexecdir],
    depends: resources,
    env: cargo_env,
    command: [
        cargo,
        'build',
        cargo_options,
        '-p',
        'podokes',
        '-p',
        'bench',
        # cargo --artifact-dir is unstable, so copy the binaries out ourselves.
        '&&',
        'cp',
        cargo_target_dir / rust_target / meson.project_name(),
        '@OUTPUT0@',
        '&&',
        'cp',
        cargo_target_dir / rust_target / fio_guard,
        '@OUTPUT1@',
    ],
)

run_target(
    'cargo-clippy',
    env: cargo_env,
    command: [
        cargo,
        'clippy',
        cargo_options,
        # The same scope as the cargo-clippy pre-commit hook: every member, every target.
        '--workspace',
        '--all-targets',
        '--all-features',
        '--',
        '-D',
        'warnings',
    ],
)

test(
    'cargo-test',
    cargo,
    # The application, bench and machine. Not meta: its tests read the git checkout, which a Flatpak
    # build does not have; make rust-test runs them.
    args: [
        'test',
        cargo_options,
        '-p',
        'podokes',
        '-p',
        'bench',
        '-p',
        'machine',
    ],
    # Tests use the build-dir schema and never touch the user's real settings.
    env: cargo_vars + {
        'GSETTINGS_SCHEMA_DIR': meson.project_build_root() / 'data',
        'GSETTINGS_BACKEND': 'memory',
    },
    timeout: 600,
    is_parallel: false,
)

# The jobs of the tests with the installed fio, on the disk of the build directory. Like scripts/fio-check.sh,
# only where fio is there.
if get_option('fio_check')
    test(
        'fio-jobs',
        cargo,
        args: [
            'test',
            cargo_options,
            '-p',
            'bench',
            '--test',
            'real_fio',
            '--',
            '--ignored',
        ],
        env: cargo_vars + {
            'PODOKES_FIO': bindir / 'fio',
        },
        timeout: 600,
        is_parallel: false,
    )
endif

# `meson devenv -C _build` exports the same environment, so plain cargo runs share the caches.
meson.add_devenv(cargo_env)
