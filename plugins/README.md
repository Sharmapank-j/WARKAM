# Plugins Directory

Future Wasmtime/WASI isolated plugins and MCP tool servers live here. Every plugin must supply a versioned `CapabilityManifest` declaring exact least-privilege `PermissionScope` entries, resource limits, risk classification, validators, and provenance before registration in `CapabilityGraph`.
