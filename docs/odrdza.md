# OdRdza build backend

OdRdza is a first-class build backend alongside Cargo, CMake, Make, npm, Python and Gradle. It owns the project's build lifecycle and delegates language-specific dependency resolution to the relevant package manager. Its descriptor is OdRdza.rdza; the RDZA package manifest is rdza.rdza.

## Backend command set

| Action | Purpose |
|---|---|
| deps | Resolve/fetch project dependencies |
| configure | Configure the project/toolchain |
| build | Configure (when defined), then build |
| test | Run project tests |
| check | Run static/type/build checks |
| install | Run the project's install/staging target |
| package | Create a distributable package |
| clean | Remove generated build artifacts |
| rebuild | Clean, then perform the build lifecycle |

Invoke them through rdza odrdza ACTION [--dir DIR]. The regular rdza install command remains the package-manager install command; backend installation is rdza odrdza install.

## Descriptor example

```text
dependencies {
    tools = ["cargo", "rustc", "pkg-config"]
    libraries = ["zlib"]
    step {
        program = "cargo"
        args = ["fetch"]
    }
}

configure {
    step {
        program = "cmake"
        args = ["-S", ".", "-B", "build"]
    }
}

build {
    step {
        program = "cmake"
        args = ["--build", "build", "--config", "Release"]
    }
}

test {
    step {
        program = "ctest"
        args = ["--test-dir", "build", "--output-on-failure"]
    }
}

check {
    step {
        program = "cmake"
        args = ["--build", "build", "--target", "help"]
    }
}

install {
    step {
        program = "cmake"
        args = ["--install", "build", "--prefix", "stage"]
    }
}

package {
    step {
        program = "tar"
        args = ["-czf", "package.tar.gz", "stage"]
    }
}

clean {
    step {
        program = "cmake"
        args = ["--build", "build", "--target", "clean"]
    }
}
```

Only the build block is mandatory. Other action sections are optional; invoking an action without a configured section returns a clear error. For this project's own OdRdza.rdza, the steps use Cargo.

## Dependency and library handling

- dependencies block, tools key: required executable tools found on PATH (for example cargo, rustc, cmake, make, npm, python, gradle, pkg-config).
- dependencies block, libraries key: native library names resolved by pkg-config or pkgconf (for example openssl, zlib, sqlite3).
- dependencies block, step blocks: dependency preparation commands, such as cargo fetch, npm ci, python -m pip install -r requirements.txt, or ./gradlew --refresh-dependencies.

Each tool used by a step is checked before the action starts. Native library flags are exported as ODRDZA_CFLAGS and ODRDZA_LIBS, and appended to CFLAGS, CPPFLAGS, CXXFLAGS, LDFLAGS and LIBS for build steps. A step's own env values override these defaults.

OdRdza checks prerequisites but does not silently install host packages. Install operating-system libraries with the platform package manager. Language dependencies are delegated to Cargo, npm, pip, Gradle or another tool via dependencies step blocks.

## Trust boundary

`OdRdza.rdza` is an executable build recipe: its configured programs and arguments run with the current user's permissions. Only run descriptors from sources you trust. The backend invokes programs directly (without a shell), but this is not a sandbox and does not make an untrusted build recipe safe. Keep secrets out of the build environment and use an isolated, unprivileged build account/container for untrusted projects.

## Step format and safety

Each step contains a program, an argument array, and optional cwd and env values:

```text
step {
    program = "cargo"
    args = ["build", "--release"]
    cwd = "."
    env {
        RUST_BACKTRACE = "1"
    }
}
```

Programs are invoked directly without a shell. Arguments are not shell-expanded. A step's working directory must remain inside the project directory. Steps run in order; a failing step stops that action. Extra arguments passed to rdza odrdza ACTION are appended to the last step.

## CI dependency audit

The CI workflow generates a temporary `Cargo.lock` before running `cargo audit` when the repository does not track a lockfile. This audits the resolved dependency graph used by the build without making RDZA's package-manager manifest depend on Cargo.
