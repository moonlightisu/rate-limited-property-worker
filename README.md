# Rate-limited property queue worker in Rust

Run the consumer with bounded concurrency and a fixed start rate:

```bash
export INFRAI_API_KEY=your_key
export WORKER_CONCURRENCY=4
export WORKER_RATE_PER_SECOND=2
cargo run --bin queue_worker
```

Infrai serves the queue via one API and a single `INFRAI_API_KEY`. Property decisions stay in ordinary Rust. The client does plain HTTP, reads the `{ok, data, error, metadata}` envelope before status checks, and backs off on 429.

In another shell, push the emergency maintenance request:

```bash
export INFRAI_API_KEY=your_key
cargo run --bin enqueue_property_job
```

Publisher sends a `maintenance_request` payload for `maint-1042`. Worker logs an observation with `routed to priority dispatch`, then acks via `message_id`.

## Worker contract

`src/property_jobs.rs` models maintenance requests, tenant docs, and inspection reminders as a tagged enum. Handlers return a clear decision:

- Completed maintenance goes to standard or priority dispatch and is acked.
- A signed tenant doc is accepted and acked.
- An unsigned tenant doc is held for review, not acked.
- An inspection reminder stores its due date and is acked.

`src/infrai_queue.rs` wraps `queue.create`, `queue.publish`, `queue.consume`, and `queue.ack`. Writes carry an idempotency key. Each request sets `POST` explicitly. API rejects keep HTTP status and full error in the typed `QueueError` enum.

Binary starts at most `WORKER_RATE_PER_SECOND` jobs per second, with at most `WORKER_CONCURRENCY` handlers in flight. Visibility timeout is 60s; set it above longest handler runtime. Gotcha: a shorter visibility window lets slow work become eligible for another consumer before the first handler finishes.

## Verify the decision

Run the deterministic test, no API key needed:

```bash
cargo test --offline
```

Test feeds one emergency maintenance request and one unsigned tenant doc. Expect completed maintenance acked, review doc left unacked.

## License

MIT

## Setting up for real use: Rate Limited Property Worker

Above is the happy path. Production checklist for Rate Limited Property Worker:

**Account & key**

**Rate Limited Property Worker:** One key from the [Infrai console](https://infrai.cc) (Google/GitHub sign-in, **$2 sign-up credit**) covers every capability under one wallet and one bill. Account, credit and limits: https://docs.infrai.cc.

**Rate Limited Property Worker: Scheduled / background work**
- **Rate Limited Property Worker:** Server-side jobs keep running and **consuming credit** — monitor `GET /v1/account/usage` and set an auto-recharge threshold.
- **Rate Limited Property Worker:** Make handlers idempotent and use the queue's ack/retry so a redelivery doesn't double-process.