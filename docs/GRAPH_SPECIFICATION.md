# Signal patch schema 1

A JSON object carries `schema: 1`, unique `nodes`, and one audio output ID.
Each node carries an ID, an operation, and an ordered list of input IDs.
`bangerlab patch inspect` reports the port domains and effective quantum.
The [arc echo](../presets/graphs/arc-echo.json) demonstrates the format.

| Operation | Input domains | Output | State or frequency |
|---|---|---|---|
| sine, noise | none | mono audio | phase or seeded stream |
| lfo | none | scalar control | updates at an integer period in samples, anchored at frame zero |
| hold | control | mono audio | explicit zero-order conversion |
| gain, soft_clip | mono audio | mono audio | stateless |
| sum, multiply | two mono audio inputs | mono audio | stateless |
| delay | mono audio | mono audio | integer sample history, initialized to zero |

The compiler validates every node and rejects cycles after removing delay
write dependencies from the instantaneous scheduling graph. Reachability
includes delay writers. The runner reads delay history for a segment, executes
the DAG, then publishes delay writes. A segment can be at most the smallest
active delay length and 128 frames. A one-sample delay works across a feedback
cycle and across arbitrary caller chunking. The declaration supports up to
256 nodes and 16 MiB of reachable delay storage.

Schema 1 signals are mono. Both domains use contiguous frame-aligned lanes,
and held control values are materialized per segment. Additional domains,
hierarchical subgraphs, imported patch inputs and general rate scheduling are
future work. [Frontier equations](research/mathematical_synthesis/README.md)
validate mathematical units in their own experimental schema.
