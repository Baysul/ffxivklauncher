# Profiling Zone Sync in a crowd

A frame can take longer because the main thread is doing more work, or because it is waiting.
Both happened in the same session. A CPU profile taken after a pause can explain the steady cost
of drawing a crowd, but it cannot identify what blocked the game during the pause.

## What the next opt-in recording needs

- Record frame intervals, sampled stacks and scheduling events at the same time. Keep a bounded
  history with a few seconds before and after each frame over 100 ms. Summarize ordinary frames
  separately. Include average FPS, 1% low and the number of frames over 100 ms.
- Align the renderer log, managed trace and Linux scheduling clocks. Map Windows thread IDs to
  Linux thread IDs for the same process lifetime. For the main, render and display threads, separate
  CPU time, runnable delay and blocked time. Track major page faults, swap traffic and memory pressure.
- [Plugin names for profiling](../src/profiling.rs) supplies method names. Collect timestamped runtime
  pause events before attributing a gap to garbage collection.
- Match a slow Vulkan submission by its thread ID and completion time. The renderer logs preparation,
  the wait for the shared queue and the Vulkan call separately. Its slowest submission can occur in a
  different frame from the longest one in the same reporting interval.

## What to check during a pause

**Pipe reads.** Match the pipe to its peer by inode while the thread is blocked. If the peer is the
Wine server, inspect its scheduling and wait state over the same interval. A later list of shared
pipes cannot establish which one the game was waiting for.

**Plugin saves.** Check for a series of file flushes on the main thread. A save can involve both a
temporary file and a database transaction, even when the method returns a task. Identify the caller
before suggesting that a plugin coalesce repeated saves. Preserve file and database durability.

**Cache lookups.** Count exact hits, case differences and missing files separately. Wine can enumerate
a large directory and convert its entries after an exact lookup misses. Check renamed and deleted
paths in the watcher. Repeated samples of a worker in a directory read can belong to a single scan.
Look for a dependency on the main thread before attributing a pause to that worker.

## What to compare during ordinary play

Keep the camera and visible actor count as similar as possible. Count skeleton refreshes around
reparenting, changed attachments, profile selections per actor and repeated reflection lookups.
Attribute work to the innermost plugin and exclude calls back into the original game function.
Only the plugin knows when it can reuse a pose or skip a refresh safely.

Keep these diagnostics opt-in. Omit full paths, command lines, pipe contents and player data from
reports. Leave the shared prefix, existing caches, plugin configuration and Wine settings untouched.
