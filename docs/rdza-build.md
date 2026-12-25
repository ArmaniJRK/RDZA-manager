# rdza-build

RDZA exposes unified build and clean commands through src/build.rs. Backends: OdRdza, Cargo, CMake, Make, npm, Python and Gradle.

OdRdza is selected when the project contains OdRdza.rdza (unless another backend is explicitly requested). Its descriptor declares required tools, pkg-config native libraries, and ordered build/clean steps. See docs/odrdza.md for the format and examples.

Other backends continue to use their native project descriptors. External toolchains must be installed on the host system.
