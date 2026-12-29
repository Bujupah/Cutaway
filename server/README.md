# Cutaway server

Online games by join code. Players connect over a WebSocket, so nobody has to open a port at home.
Games live in memory: there is no database and nothing is stored about players.

```
cargo run -p cutaway-server
```

| Setting | Default | |
|---|---|---|
| `HOST` | `127.0.0.1` | Use `0.0.0.0` to accept other machines, as hosting services need |
| `PORT` | `5925` | Hosting services usually set this |

Point the game at it with `CUTAWAY_SERVER=ws://127.0.0.1:5925 cargo run`.

- `rooms.rs` holds the games. The server runs the same rules as the game (`../sim`), stamps every action and tells both players.
- `lib.rs` is the network: `/play` for games, `/health` for hosting services, `/live` for a public page of rooms and players.
- `/live` updates in the browser every second. `/live.json` is the same picture as JSON. Join codes and room keys are left out, so watching the page does not let anyone join.
- **Restart**: players reconnect by themselves and bring their copy of the game, from which the room is rebuilt.
- **Empty rooms** are forgotten after 30 minutes. Their clock stands still meanwhile.
- **Versions**: `wire::version()` changes by itself when puzzles or saved data change. Old games are told to update, so
  deploy the server together with a new version of the game.
- **One instance only.** Two copies would not know each other's rooms.

The public one is `wss://cutaway-server.onrender.com`, which the game uses unless told otherwise. After changing
`server/` or `sim/`, press Manual Deploy in Render: pushes alone only redeploy it once Render is connected to the GitHub
account. On the free plan it sleeps when idle, so the first player may wait about a minute.

Render: runtime Rust, build `cargo build --release --locked -p cutaway-server`, start `./target/release/cutaway-server`,
`HOST=0.0.0.0`, health check `/health`.
