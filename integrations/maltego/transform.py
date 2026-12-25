"""Local, passive Maltego transforms for COLA package metadata.

No network lookups or target scanning are performed by this integration.
"""

from maltego.server import (
    MaltegoContext,
    MaltegoEntity,
    MaltegoServerSettings,
    register_transform,
    run_server,
    setup,
)


def package_summary(name: str, version: str) -> str:
    name = name.strip()
    version = version.strip()
    if not name or not version:
        raise ValueError("package name and version are required")
    if any(ord(ch) < 32 or ord(ch) == 127 for ch in name + version):
        raise ValueError("control characters are not allowed")
    return f"COLA package {name} ({version})"


@register_transform(
    display_name="COLA Package Summary [COLA]",
    transform_set="COLA",
)
async def cola_package_summary(
    input_entity: MaltegoEntity,
    context: MaltegoContext,
) -> MaltegoEntity:
    """Convert a package-like input entity into a passive COLA summary."""
    value = str(input_entity.value)
    summary = package_summary(value, "unspecified")
    context.log.inform("Generated a local COLA package summary")
    return MaltegoEntity["maltego.Phrase"](summary)  # type: ignore


if __name__ == "__main__":
    settings = MaltegoServerSettings(
        server_name="COLA Maltego Transforms",
        ns="cola.maltego",
        author="COLA Project",
    )
    setup(settings)
    run_server(settings=settings)
