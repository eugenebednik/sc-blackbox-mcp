---
title: A client in another language
summary: Read this before you write a client in TypeScript, Go, Python or C#. What every client must do, the schema files, and the lines for each language, with which were run and which were not.
order: 70
---
# A client in another language

"The SDK is for Rust." Its schemas "are standard Protocol Buffers files. A client in another
language must send the passphrase metadata with every call. ... The SDK has no samples for
other languages." (SDK, `docs/telemetry-service.md`, lines 146 and 157 to 160)

So in another language you write the client yourself, with any gRPC library. The service is
`sc.game.telemetry.v1.GameTelemetryService`, with three calls: `TelemetryStream`,
`ListTriggerableActions` and `TriggerGameAction`.

| Language | State of the lines below |
|---|---|
| TypeScript on Node | Run against the fake game. A full client is `src/telemetry-client.ts` of the example `examples/phone-dashboard`, which you have already: the guide `building-apps`, under "Where the example's files are", says where. |
| Go | Run against the fake game. |
| Python | **Not run.** Nothing could be installed on the machine this was written on. |
| C# | **Not run.** For the same reason. |

Nothing was run on Windows or against a real game.

## What every client must do

The numbers are the SDK's own. `telemetry_client_constants` returns them with their places.

1. **No TLS.** The service "doesn't encrypt the connection" (`docs/telemetry-service.md`,
   line 63). Use a plain channel to `127.0.0.1:2942`. Tell the library to use no proxy: some
   send a call to this computer through the proxy that `http_proxy` names, and the proxy
   would be sent the passphrase. The gRPC libraries for Node and for Python do.
2. **The passphrase on every call**, as metadata: `authorization: Bearer <passphrase>`.
   "`Bearer ` is case-sensitive." (lines 88 to 94) Check the passphrase first (guide
   `passphrase`), and never take it from the command line.
3. **Timeouts.** 5 seconds to connect, 5 seconds for `ListTriggerableActions` and
   `TriggerGameAction`. No timeout on the stream.
4. **Messages up to 1 MiB.**
5. **The order:** connect, ask for the list of actions, then open the stream. The first call
   shows whether the passphrase is right.
6. **After `UNAUTHENTICATED`, stop.** No further call until there is a new passphrase. Then
   wait one second and try once.
7. **After any other failure, wait and try again:** 1, 2, 4, 8, 16, then 30 seconds, each
   up to 20% longer or shorter at random (guide `connection`).
8. **Keep "absent" apart from zero** (guide `frames`). Each language below says how.
9. **Do not let the library retry by itself.** One try is one call, so that the waits above
   are the only ones.

## Get the schema files

Two files, from the SDK release your client is built for. You have them already: the
skill's folder `references/sdk` holds them under `proto/`, with CIG's `LICENSE` and `NOTICE`,
and `sc-blackbox-mcp skill` writes the same folder (guide `building-apps`, "Where the
example's files are"). In CIG's repository, <https://github.com/cig-oss/starcitizen-sdk> at
the tag `sc-5.0.4`, they are:

```
crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/api.proto
crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto
```

Keep the folders `sc/game/telemetry/v1/`: `api.proto` imports the other file by that path.
Below, `PROTO_ROOT` is the folder that holds `sc/`.

The copies stay CIG's: "Include this licence and required notices with every copy. Identify
changes." (SDK, `LICENSE`, line 13) So copy the SDK's `LICENSE` and `NOTICE` beside them,
change nothing, and note the release they came from. The folder `sdk/sc-5.0.4/` of
`examples/phone-dashboard` shows one way, with a file `PROVENANCE.md`.

## TypeScript on Node (run)

Needs Node 22.18 or newer, which runs TypeScript files directly, and two packages:
`@grpc/grpc-js` and `@grpc/proto-loader` (the example uses `^1.14.7` and `^0.8.1`). The
schema files are loaded as they are. No code is generated, so `protoc` is not needed.

```ts
import grpc from '@grpc/grpc-js';
import protoLoader from '@grpc/proto-loader';

const definition = protoLoader.loadSync('sc/game/telemetry/v1/api.proto', {
  includeDirs: [PROTO_ROOT],
  keepCase: true,   // hydrogen_fuel, not hydrogenFuel
  enums: String,    // the schema's own enum names
  longs: String,    // 64-bit numbers as text
  defaults: true,   // a plain number that is 0 reads as 0
  oneofs: true,     // an absent `optional` field is left out
});
const loaded = grpc.loadPackageDefinition(definition) as any;
const Service = loaded.sc.game.telemetry.v1.GameTelemetryService;

const client = new Service(address, grpc.credentials.createInsecure(), {
  'grpc.max_receive_message_length': 1024 * 1024,
  'grpc.enable_http_proxy': 0, // the game is on this computer: see rule 1
});

const metadata = new grpc.Metadata();
metadata.set('authorization', `Bearer ${passphrase}`);

client.ListTriggerableActions({}, metadata, { deadline: Date.now() + 5000 }, (error: any, response: any) => {
  if (error) { /* error.code === grpc.status.UNAUTHENTICATED, and so on */ return; }
  const stream = client.TelemetryStream({}, metadata);
  stream.on('data', (frame: any) => {
    const instruments = frame.vehicle?.state?.flight?.instruments;
    if (instruments == null) { /* not in a vehicle */ return; }
    // altitude is `optional` in the schema: undefined means the game did not send it
    const altitude = instruments.altitude === undefined ? 'no data' : `${instruments.altitude.toFixed(0)} m`;
  });
  stream.on('error', (streamError: any) => { /* the stream ended with streamError.code */ });
});
```

Run against `sc-blackbox-mcp mock --passphrase test-passphrase`, a script with these lines
printed:

```
actions: 194 can be triggered
frame 1000 | speed 0.0 m/s | altitude 190 m
frame 1020 | speed 73.3 m/s | altitude 24714 m
frame 1040 | speed 220.0 m/s | altitude no data
```

With a wrong passphrase the first call failed with `UNAUTHENTICATED`; with nothing
listening, with `UNAVAILABLE`.

Absent in this setup: a whole part that is absent is `null` or `undefined` (test with
`== null`); an absent `optional` field is `undefined`; a plain number that was not sent is
`0`. Add `'grpc.enable_retries': 0` to the client's options for rule 9.

An action is one more call, sent when the player presses a button and at no other time
(guide `actions`). Take its name from the list of actions:

```ts
client.TriggerGameAction({ action_name: 'v_lights' }, metadata, { deadline: Date.now() + 5000 }, (error: any, response: any) => {
  if (error) { /* the call failed: error.code, as for the other calls. Do not send it again by yourself. */ return; }
  // response.status is a name such as 'TRIGGER_GAME_ACTION_STATUS_OK'; response.message may say more
});
```

A hold is the same call with `hold_ms`, only for an action whose `holdable` is true:
`{ action_name: 'v_invoke_ping', hold_ms: 800 }`. Against
`sc-blackbox-mcp mock --passphrase test-passphrase`, a script that sent one of each, 300 ms
apart, printed:

```
v_lights: TRIGGER_GAME_ACTION_STATUS_OK
v_invoke_ping, held 800 ms: TRIGGER_GAME_ACTION_STATUS_OK
```

That fake game answers `OK` to every action. `telemetry_mock_start` with `trigger_status_for`
gives an action another answer (guide `testing`).

`src/telemetry-client.ts` of `examples/phone-dashboard` is the full client: the timeouts,
the waits, the stop after a refusal, the contract kept between frames. The same file is the
client of the repository's smaller example, `examples/typescript`, whose 29 tests run it
against the fake game.

## Go (run)

To build: Go, the Protocol Buffers compiler `protoc`, and the two plug-ins `protoc-gen-go`
and `protoc-gen-go-grpc`. To run: nothing. The result is one program file.

The schema files name no Go package, so the command names one. Run it in the module's
folder; the module here is `example.com/telemetry`:

```
protoc -I PROTO_ROOT \
  --go_out=. --go_opt=module=example.com/telemetry \
  --go_opt=Msc/game/telemetry/v1/api.proto=example.com/telemetry/telemetrypb \
  --go_opt=Msc/game/telemetry/v1/types.proto=example.com/telemetry/telemetrypb \
  --go-grpc_out=. --go-grpc_opt=module=example.com/telemetry \
  --go-grpc_opt=Msc/game/telemetry/v1/api.proto=example.com/telemetry/telemetrypb \
  --go-grpc_opt=Msc/game/telemetry/v1/types.proto=example.com/telemetry/telemetrypb \
  sc/game/telemetry/v1/api.proto sc/game/telemetry/v1/types.proto
```

It writes `telemetrypb/api.pb.go`, `types.pb.go` and `api_grpc.pb.go`. Then:

```go
conn, err := grpc.NewClient(address,
    grpc.WithTransportCredentials(insecure.NewCredentials()),
    grpc.WithDefaultCallOptions(grpc.MaxCallRecvMsgSize(1024*1024)))
client := pb.NewGameTelemetryServiceClient(conn)

withPassphrase := func(ctx context.Context) context.Context {
    return metadata.AppendToOutgoingContext(ctx, "authorization", "Bearer "+passphrase)
}

listCtx, cancel := context.WithTimeout(withPassphrase(context.Background()), 5*time.Second)
actions, err := client.ListTriggerableActions(listCtx, &pb.ListTriggerableActionsRequest{})
cancel()

streamCtx, stop := context.WithCancel(withPassphrase(context.Background()))
defer stop()
stream, err := client.TelemetryStream(streamCtx, &pb.TelemetryStreamRequest{})
for {
    frame, err := stream.Recv()
    if err != nil { break } // status.Code(err) says why: codes.Unauthenticated, codes.Unavailable ...
    instruments := frame.GetVehicle().GetState().GetFlight().GetInstruments()
    if instruments == nil { continue } // not in a vehicle
    if instruments.Altitude != nil { /* *instruments.Altitude, in metres */ }
}
```

The imports are `google.golang.org/grpc` with its packages `codes`, `credentials/insecure`,
`metadata` and `status`, and the generated package as `pb`.

Run with Go 1.27.5, grpc v1.86.0, protobuf v1.36.12 and protoc 37.0 against the fake game,
a program with these lines printed the same four lines as the TypeScript one, and took the
`codes.Unauthenticated` branch for a wrong passphrase and `codes.Unavailable` with nothing
listening.

Absent in Go: an `optional` field is a pointer, and `nil` means the game did not send it.
The `Get...()` functions return zero for an absent value, so do not use them where absent
matters. An absent part is a `nil` message.

## Python (not run)

Needs Python and the packages `grpcio` and `grpcio-tools`.

```
python -m grpc_tools.protoc -I PROTO_ROOT --python_out=. --grpc_python_out=. \
  sc/game/telemetry/v1/api.proto sc/game/telemetry/v1/types.proto
```

```python
import grpc
from sc.game.telemetry.v1 import api_pb2, api_pb2_grpc

channel = grpc.insecure_channel(address, options=[
    ("grpc.max_receive_message_length", 1024 * 1024),
    ("grpc.enable_retries", 0),
    ("grpc.enable_http_proxy", 0),  # the game is on this computer: see rule 1
])
grpc.channel_ready_future(channel).result(timeout=5)
client = api_pb2_grpc.GameTelemetryServiceStub(channel)
metadata = (("authorization", f"Bearer {passphrase}"),)

try:
    actions = client.ListTriggerableActions(
        api_pb2.ListTriggerableActionsRequest(), metadata=metadata, timeout=5)
    for frame in client.TelemetryStream(api_pb2.TelemetryStreamRequest(), metadata=metadata):
        if not frame.HasField("vehicle"):
            continue  # not in a vehicle
        instruments = frame.vehicle.state.flight.instruments
        altitude = instruments.altitude if instruments.HasField("altitude") else None
except grpc.RpcError as error:
    if error.code() == grpc.StatusCode.UNAUTHENTICATED:
        ...  # stop: no further call until there is a new passphrase
```

Absent in Python: ask `HasField("name")` for a part and for an `optional` field. Reading
an absent one gives a default, not `None`.

## C# (not run)

Needs the .NET SDK to build, and the packages `Grpc.Net.Client`, `Google.Protobuf` and
`Grpc.Tools`. In the project file:

```xml
<Protobuf Include="sdk\proto\sc\game\telemetry\v1\*.proto" ProtoRoot="sdk\proto" GrpcServices="Client" />
```

```csharp
using Grpc.Core;
using Grpc.Net.Client;
using Sc.Game.Telemetry.V1;

using var channel = GrpcChannel.ForAddress("http://127.0.0.1:2942",
    new GrpcChannelOptions
    {
        MaxReceiveMessageSize = 1024 * 1024,
        HttpHandler = new SocketsHttpHandler { UseProxy = false }, // see rule 1
    });
var client = new GameTelemetryService.GameTelemetryServiceClient(channel);
var headers = new Metadata { { "authorization", $"Bearer {passphrase}" } };

try
{
    var actions = await client.ListTriggerableActionsAsync(
        new ListTriggerableActionsRequest(), headers, deadline: DateTime.UtcNow.AddSeconds(5));
    using var call = client.TelemetryStream(new TelemetryStreamRequest(), headers);
    await foreach (var frame in call.ResponseStream.ReadAllAsync())
    {
        var instruments = frame.Vehicle?.State?.Flight?.Instruments;
        if (instruments is null) continue; // not in a vehicle
        float? altitude = instruments.HasAltitude ? instruments.Altitude : null;
    }
}
catch (RpcException error) when (error.StatusCode == StatusCode.Unauthenticated)
{
    // stop: no further call until there is a new passphrase
}
```

Here `http://` only says "no TLS" to the library; the game's address is still
`127.0.0.1:2942`. Absent in C#: an absent part is `null`; an `optional` field has a
`Has...` property.

## Check your client against the fake game

Whatever the language, do not trust the lines above until your own client passed these:

1. `telemetry_mock_start` with `passphrase: "test-passphrase"`. Point the client at the
   address. It must list 194 actions and read frames.
2. Read the same values with `telemetry_fields` and compare.
3. Wait two seconds: the altitude becomes absent. The client must show "no data", not 0.
4. Start the client with a wrong passphrase. It must stop after the first refusal:
   `telemetry_mock_status` shows `rejected_calls` at 1, and it stays there.
5. The failures in the guide `testing`, one by one.
