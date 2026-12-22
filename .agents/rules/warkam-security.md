---
trigger: always_on
---

# WARKAM Security Rules

- Never allow unrestricted `root`/`su` access or bypass `PrivilegedExecutionBroker`.
- Never disable mandatory observer safety or verification hard-gate overrides.
- Never allow autonomous evolution to modify `ProtectedPolicyKernel`, permissions, or verifiers.
- Never commit API keys, model weights (`*.gguf`), user memory stores, patient data, or rooted-device credentials.
- Never fabricate test results, audit logs, proof-of-completion attestations, or benchmark scores.
- Never introduce paid cloud infrastructure or deploy externally without explicit user authorization.
