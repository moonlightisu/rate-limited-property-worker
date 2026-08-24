# Rate-limited property queue worker in Rust

Start the consumer with bounded concurrency and a fixed job-start rate:

```bash
export INFRAI_API_KEY=your_key
export WORKER_CONCURRENCY=4
export WORKER_RATE_PER_SECOND=2
cargo run --bin queue_worker
```

Infrai gives you the queue through one API and a single `INFRAI_API_KEY`; this service keeps property-management logic in plain Rust. The client is ordinary HTTP, reads the `{ok, data, error, metadata}` envelope before interpreting status, and backs off on HTTP 429.

In another terminal, publish the included emergency maintenance request:

```bash
export INFRAI_API_KEY=your_key
cargo run --bin enqueue_property_job
```

The publisher sends a `maintenance_request` payload for `maint-1042`. The worker emits an observation containing `routed to priority dispatch`, then acknowledges that message by `message_id`.

## Worker contract

`src/property_jobs.rs` models maintenance requests, tenant documents, and inspection reminders as a tagged enum. Each handler returns a visible decision:

- Completed maintenance is routed to standard or priority dispatch and acknowledged.
- A signed tenant document is accepted and acknowledged.
- An unsigned tenant document is retained for review rather than acknowledged.
- An inspection reminder records its due date and is acknowledged.

`src/infrai_queue.rs` is the narrow boundary around `queue.create`, `queue.publish`, `queue.consume`, and `queue.ack`. Write calls carry an idempotency key. Every request declares `POST` explicitly. API rejections retain the HTTP status and complete error object in the typed `QueueError` enum.

The executable starts at most `WORKER_RATE_PER_SECOND` jobs each second and permits at most `WORKER_CONCURRENCY` handlers in flight. The visibility timeout is 60 seconds, so set it above the longest expected handler duration. That is the operational gotcha: a shorter visibility window can make slow work eligible for another consumer before the first handler finishes.

## Verify the decision

Run the deterministic test without an API key:

```bash
cargo test --offline
```

The test supplies one emergency maintenance request and one unsigned tenant document. It expects the completed maintenance work to be acknowledged and the document requiring review to remain unacknowledged.

## License

MIT

## Setting up for real use: Rate Limited Property Worker

Above is the happy path. The production checklist: The details below apply to Rate Limited Property Worker.

**Account & key**

**Rate Limited Property Worker:** One key from the [Infrai console](https://infrai.cc) (Google/GitHub sign-in, **$2 sign-up credit**) covers every capability under one wallet and one bill. Account, credit and limits: https://docs.infrai.cc.

**Rate Limited Property Worker: Scheduled / background work**
- **Rate Limited Property Worker:** Server-side jobs keep running and **consuming credit** — monitor `GET /v1/account/usage` and set an auto-recharge threshold.
- **Rate Limited Property Worker:** Make handlers idempotent and use the queue's ack/retry so a redelivery doesn't double-process.