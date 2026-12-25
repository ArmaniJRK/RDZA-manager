# rdza-build

RDZA provides a shared build interface through rdza build and rdza clean. Backends are auto-detected or selected with --system: OdRdza, Cargo, CMake, Make, npm, Python and Gradle/Kotlin.

OdRdza adds explicit lifecycle actions: deps, configure, build, test, check, install, package, clean and rebuild. Run them as rdza odrdza ACTION. See odrdza.md for the descriptor format, dependency declarations and examples.