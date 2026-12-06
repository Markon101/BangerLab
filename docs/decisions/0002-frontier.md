# 0002 — Mathematical experiments stay opt-in

Status: accepted.

Use a bounded typed equation VM for candidate proposals and replay. Its
ordinary dependencies have a strict register order. An explicit lag reads
previous-frame state and commits after evaluation. Separate cost budgets,
finite/peak checks, seed, ancestry, and descriptors support auditing. Instrument
kernels retain a stable performance baseline while higher-dimensional and
stateful experiments acquire independent controls. Reconsider a shared IR
once a patch-to-voice adapter and control-rate execution are measured.
