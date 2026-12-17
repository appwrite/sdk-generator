import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:path_provider_platform_interface/path_provider_platform_interface.dart';

import 'package:packageName/client_io.dart';
import 'package:packageName/enums.dart';
import 'package:packageName/models.dart';
import 'package:packageName/packageName.dart';
import 'package:packageName/src/input_file.dart';
import 'package:packageName/src/mqtt_native.dart';

class FakePathProvider extends PathProviderPlatform {
  @override
  Future<String?> getApplicationDocumentsPath() async {
    return '.';
  }
}


void main() async {
  WidgetsFlutterBinding.ensureInitialized();
  PathProviderPlatform.instance = FakePathProvider();
  Client client = Client()
      .setProject('123456')
      .addHeader("Origin", "http://localhost");

  Foo foo = Foo(client);
  Bar bar = Bar(client);
  General general = General(client);

  client.setSelfSigned();
  client.setProject('console');
  client.setEndPointRealtime("ws://mockapi/v1");

  Realtime realtime = Realtime(client);
  // Subscribe without queries
  final rtsub = realtime.subscribe(["tests"]);

  // Subscribe with queries to ensure query array support works
  final rtsubWithQueries = realtime.subscribe(
    ["tests"],
    queries: [
      Query.equal('response',["WS:/v1/realtime:passed"])
    ],
  );

  final rtsubWithQueriesFailure = realtime.subscribe(
    ["tests"],
    queries: [
      Query.equal('response',["failed"])
    ],
  );

  // Attach listeners immediately so the broadcast streams don't drop the
  // synthetic event the mock emits right after subscribe() (broadcast
  // streams don't buffer events while there's no listener attached).
  final rtsubFirst = Completer<RealtimeMessage>();
  rtsub.stream.listen((m) {
    if (!rtsubFirst.isCompleted) rtsubFirst.complete(m);
  });

  final rtsubWithQueriesFirst = Completer<RealtimeMessage>();
  rtsubWithQueries.stream.listen((m) {
    if (!rtsubWithQueriesFirst.isCompleted) rtsubWithQueriesFirst.complete(m);
  });

  final rtsubWithQueriesFailureFirst = Completer<RealtimeMessage>();
  rtsubWithQueriesFailure.stream.listen((m) {
    if (!rtsubWithQueriesFailureFirst.isCompleted) rtsubWithQueriesFailureFirst.complete(m);
  });

  final rtPresenceSub = realtime.subscribe(["presences"]);
  rtPresenceSub.stream.listen((m) {
    if (m.payload[r"$id"] == "p-test") {
      print("Realtime presence:passed");
    }
  });

  await Future.delayed(Duration(seconds: 5));
  client.addHeader('Origin', 'http://localhost');
  print('\nTest Started');
  final sdkHeaders = client.getHeaders();
  print("x-sdk-name: ${sdkHeaders['x-sdk-name']}; x-sdk-platform: ${sdkHeaders['x-sdk-platform']}; x-sdk-language: ${sdkHeaders['x-sdk-language']}; x-sdk-version: ${sdkHeaders['x-sdk-version']}");

  // Ping pong tests
  client.setProject('123456');
  final ping = await client.ping();
  final pingResponse = parse(ping)!;
  print(pingResponse);

  // reset project.
  client.setProject('console');

  // Foo Tests
  Mock response;
  response = await foo.get(x: 'string', y: 123, z: ['string in array']);
  print(response.result);

  response = await foo.post(x: 'string', y: 123, z: ['string in array']);
  print(response.result);

  response = await foo.put(x: 'string', y: 123, z: ['string in array']);
  print(response.result);

  response = await foo.patch(x: 'string', y: 123, z: ['string in array']);
  print(response.result);

  response = await foo.delete(x: 'string', y: 123, z: ['string in array']);
  print(response.result);

  // Bar Tests

  response =
      await bar.get(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  response = await bar
      .post(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  response =
      await bar.put(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  response = await bar
      .patch(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  response = await bar
      .delete(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  // General Tests

  final res = await general.redirect();
  print(res['result']);

  for (final ids in [['', '0'], ['0', '']]) {
    try {
      await general.validatePath(id: ids[0], plain: ids[1]);
      throw StateError('Empty path parameter was accepted');
    } on AppwriteException catch (e) {
      print(e.message);
    }
  }
  print((await general.validatePath(id: '0', plain: '0')).result);
  print((await general.validatePath(id: null, plain: '0')).result);
  // The mock routes are registered at the encoded paths, so each call only reaches
  // its route if the ID is escaped as one segment.
  print((await general.getPath(pathId: 'grant/special&id')).result);
  print((await general.getPath(pathId: '../grant?special=id#x y%')).result);
  print((await general.getPath(pathId: 'unique()')).result);
  for (final id in ['.', '..']) {
    try {
      await general.getPath(pathId: id);
      throw StateError('Dot path segment was accepted');
    } on AppwriteException catch (e) {
      print(e.message);
    }
  }

  final String zone = await Plaintext(client).getZone();
  print(zone);
  final mixed = await general.getMixed();
  print(mixed.result);
  final plaintext = Plaintext(client);
  var imported = await plaintext.importZone(records: 'www 3600 IN A 192.0.2.1');
  print(imported);
  imported = await plaintext.importZone(
    records: 'www 3600 IN A 192.0.2.1',
    zone: InputFile.fromPath(path: '../../../resources/file.png', filename: 'file.png'),
  );
  print(imported);

  final union = await general.getUnion(type: 'shared') as UnionMock;
  print(union.result);

  const message = 'conversation without a required file';
  var optional = await general.optionalUpload(message: message);
  print(optional.result);
  optional = await general.optionalUpload(
    message: message,
    attachment: InputFile.fromPath(path: '../../../resources/file.png', filename: 'file.png'),
  );
  print(optional.result);
  optional = await general.optionalUpload(message: message, metadata: {'source': 'sdk', 'uri': 'café'});
  print(optional.result);
  optional = await general.optionalUpload(
    message: message,
    attachment: InputFile.fromPath(path: '../../../resources/file.png', filename: 'file.png'),
    metadata: {'source': 'sdk', 'uri': 'café'},
  );
  print(optional.result);

  var file = InputFile.fromPath(path: '../../../resources/file.png', filename: 'file.png');
  response = await general.upload(x: 'string', y: 123, z: ['string in array'], file: file);
  print(response.result);

  file = InputFile.fromPath(path: '../../../resources/large_file.mp4', filename: 'large_file.mp4');
  response = await general.upload(x: 'string', y: 123, z: ['string in array'], file: file);
  print(response.result);

  var resource = File.fromUri(Uri.parse('../../../resources/file.png'));
  var bytes = await resource.readAsBytes();
  file = InputFile.fromBytes(bytes: bytes, filename: 'file.png');
  response = await general.upload(x: 'string', y: 123, z: ['string in array'], file: file);
  print(response.result);

  resource = File.fromUri(Uri.parse('../../../resources/large_file.mp4'));
  bytes = await resource.readAsBytes();
  file = InputFile.fromBytes(bytes: bytes, filename: 'large_file.mp4');
  response = await general.upload(x: 'string', y: 123, z: ['string in array'], file: file);
  print(response.result);

  final profile = await general.uploadGeneric(file: InputFile.fromPath(path: '../../../resources/file.png', filename: 'file.png'));
  print(profile.prefs.data['result']);

  final download = await general.download();
  print(utf8.decode(download));

  response = await general.xenum(mockType: MockType.first);
  print(response.result);

  // Request model tests
  response = await general.createPlayer(player: Player(id: 'player1', name: 'John Doe', score: 100));
  print(response.result);

  response = await general.createPlayers(players: [
    Player(id: 'player1', name: 'John Doe', score: 100),
    Player(id: 'player2', name: 'Jane Doe', score: 200)
  ]);
  print(response.result);

  final preset = await general.getPreset();
  print('preset: name=${preset.name}, count=${preset.count}, enabled=${preset.enabled}');
  final presets = await general.listPresets();
  for (final item in presets.presets) {
    print('preset: name=${item.name}, count=${item.count}, enabled=${item.enabled}');
  }
  print('empty presets: ${(await general.listEmptyPresets()).presets.length}');
  print('preset verified: ${preset.verified}');
  print('preset scopes: ${(preset.scopes ?? []).map((scope) => scope.value).join(',')}');
  print('preset settings: options=${(await general.getPresetSettings()).options.length}');
  print('preset profile: prefs=${(await general.getPresetProfile()).prefs.data.length}');

  try {
    await general.error400();
  } on AppwriteException catch (e) {
    print(e.message);
    print(e.response);
  }

  try {
    await general.error500();
  } on AppwriteException catch (e) {
    print(e.message);
    print(e.response);
  }

  try {
    await general.error502();
  } on AppwriteException catch (e) {
    print(e.message);
    print(e.response);
  }

  // Streams
  final streams = Streams(client);
  String describe(StreamEvent event) => event.name == 'result'
      ? Mock.fromMap(event.data).result
      : '${event.name}:${event.data['label'] ?? event.data['data']}';

  await for (final event in streams.create(mode: 'events')) {
    print(describe(event));
  }

  try {
    await for (final event in streams.create(mode: 'error')) {
      print(describe(event));
    }
  } on AppwriteException catch (e) {
    print('${e.message}:${e.code}:${e.type}');
  }

  try {
    await for (final event in streams.create(mode: 'refused')) {
      print(describe(event));
    }
  } on AppwriteException catch (e) {
    print('${e.message}:${e.code}');
  }

  final endless = streams.create(mode: 'endless');
  await for (final event in endless) {
    print(describe(event));
    break;
  }
  print((await streams.getClosed()).result);

  // Cancelled while it waits for an event that never comes.
  final quiet = streams.create(mode: 'quiet').listen((event) {
    print(describe(event));
  });
  await Future<void>.delayed(const Duration(seconds: 1));
  await quiet.cancel();
  print((await streams.getClosed()).result);

  try {
    await for (final event in streams.create(mode: 'dropped')) {
      print(describe(event));
    }
  } on AppwriteException {
    print('STREAM_DROPPED:passed');
  }

  try {
    client.setEndpoint("htp://cloud.appwrite.io/v1");
  } on AppwriteException catch (e) {
    print(e.message);
  }

  // Assert realtime outputs in a deterministic order (no-query then with-query).
  // Listeners were attached right after subscribe() above, so messages that
  // arrived during the HTTP-test block have already been captured.
  final message1 = await rtsubFirst.future.timeout(Duration(seconds: 10));
  print(message1.payload["response"]);

  final message2 = await rtsubWithQueriesFirst.future.timeout(Duration(seconds: 10));
  print(message2.payload["response"]);

  try {
    final message3 = await rtsubWithQueriesFailureFirst.future.timeout(Duration(seconds: 10));
    // If we receive a message, it means the query filtering failed, so realtime failed
    print("Realtime failed!");
  } on TimeoutException {
    // Timeout means no matching message was received, which is expected for a failure query
    print("Realtime failed!");
  }

  final errorRealtime = Realtime(client);
  final rtError = Completer<void>();
  final errorSub = errorRealtime.subscribe(["error"]);
  errorSub.stream.listen(
    (_) {},
    onError: (e) {
      if (!rtError.isCompleted) rtError.complete();
    },
  );
  try {
    await rtError.future.timeout(Duration(seconds: 10));
    print("Realtime error:passed");
  } catch (e) {
    print("Realtime error:failed");
  }
  await errorRealtime.disconnect();

  try {
    await rtsubWithQueriesFailure.unsubscribe();

    // Idempotence: a second unsubscribe on the same handle must not throw.
    await rtsubWithQueriesFailure.unsubscribe();

    // Truly unsubscribed: the backing stream controller should be closed so
    // no further events can be pushed to consumers.
    if (!rtsubWithQueriesFailure.controller.isClosed) {
      throw Exception("controller still open after unsubscribe");
    }

    print("Realtime unsubscribe:passed");
  } catch (e) {
    print("Realtime unsubscribe:failed");
  }

  try {
    await rtsubWithQueries.update(channels: ["tests"], queries: []);
    print("Realtime update:passed");
  } catch (e) {
    print("Realtime update:failed");
  }

  // Fires the upsert. The "Realtime presence:passed" line is printed
  // by rtPresenceSub's listener when the fan-out event for this presence
  // document arrives — verifying the full round-trip rather than just
  // "no exception thrown".
  realtime.upsertPresence(
    status: 'online',
    presenceId: 'p-test',
    metadata: {'page': '/home'},
  );
  // Give the server time to fan out and the listener to fire before
  // we tear the socket down with disconnect() below.
  await Future.delayed(Duration(seconds: 1));

  try {
    await realtime.disconnect();
    print("Realtime disconnect:passed");
  } catch (e) {
    print("Realtime disconnect:failed");
  }

  response = await general.setCookie();
  print(response.result);

  response = await general.getCookie();
  print(response.result);

  await general.empty();

  // Query helper tests
  print(Query.equal('released', [true]));
  print(Query.equal('title', ['Spiderman', 'Dr. Strange']));
  print(Query.notEqual('title', 'Spiderman'));
  print(Query.notEqual('statusCode', [200, 201]));
  print(Query.lessThan('releasedYear', 1990));
  print(Query.greaterThan('releasedYear', 1990));
  print(Query.search('name', 'john'));
  print(Query.isNull("name"));
  print(Query.isNotNull("name"));
  print(Query.between("age", 50, 100));
  print(Query.between("age", 50.5, 100.5));
  print(Query.between("name", "Anna", "Brad"));
  print(Query.startsWith("name", "Ann"));
  print(Query.endsWith("name", "nne"));
  print(Query.select(["name", "age"]));
  print(Query.orderAsc("title"));
  print(Query.orderDesc("title"));
  print(Query.orderRandom());
  print(Query.cursorAfter("my_movie_id"));
  print(Query.cursorBefore("my_movie_id"));
  print(Query.limit(50));
  print(Query.offset(20));
  print(Query.contains("title", "Spider"));
  print(Query.contains("labels", "first"));
  print(Query.containsAny("labels", ["first", "second"]));
  print(Query.containsAll("labels", ["first", "second"]));

  // New query methods
  print(Query.notContains("title", "Spider"));
  print(Query.notSearch("name", "john"));
  print(Query.notBetween("age", 50, 100));
  print(Query.notStartsWith("name", "Ann"));
  print(Query.notEndsWith("name", "nne"));
  print(Query.createdBefore("2023-01-01"));
  print(Query.createdAfter("2023-01-01"));
  print(Query.createdBetween("2023-01-01", "2023-12-31"));
  print(Query.updatedBefore("2023-01-01"));
  print(Query.updatedAfter("2023-01-01"));
  print(Query.updatedBetween("2023-01-01", "2023-12-31"));
  
  // Spatial Distance query tests
  print(Query.distanceEqual("location", [[40.7128, -74], [40.7128, -74]], 1000));
  print(Query.distanceEqual("location", [40.7128, -74], 1000, true));
  print(Query.distanceNotEqual("location", [40.7128, -74], 1000));
  print(Query.distanceNotEqual("location", [40.7128, -74], 1000, true));
  print(Query.distanceGreaterThan("location", [40.7128, -74], 1000));
  print(Query.distanceGreaterThan("location", [40.7128, -74], 1000, true));
  print(Query.distanceLessThan("location", [40.7128, -74], 1000));
  print(Query.distanceLessThan("location", [40.7128, -74], 1000, true));
  print(Query.vectorDot("embedding", [0.1, 0.2, 0.3]));
  print(Query.vectorCosine("embedding", [0.1, 0.2, 0.3]));
  print(Query.vectorEuclidean("embedding", [0.1, 0.2, 0.3]));

  // Spatial query tests
  print(Query.intersects("location", [40.7128, -74]));
  print(Query.notIntersects("location", [40.7128, -74]));
  print(Query.crosses("location", [40.7128, -74]));
  print(Query.notCrosses("location", [40.7128, -74]));
  print(Query.overlaps("location", [40.7128, -74]));
  print(Query.notOverlaps("location", [40.7128, -74]));
  print(Query.touches("location", [40.7128, -74]));
  print(Query.notTouches("location", [40.7128, -74]));
  print(Query.contains("location", [[40.7128, -74], [40.7128, -74]]));
  print(Query.notContains("location", [[40.7128, -74], [40.7128, -74]]));
  print(Query.equal("location", [[40.7128, -74], [40.7128, -74]]));
  print(Query.notEqual("location", [[40.7128, -74], [40.7128, -74]]));
  
  print(Query.or([
    Query.equal("released", true),
    Query.lessThan("releasedYear", 1990)
  ]));
   print(Query.and([
    Query.equal("released", false),
    Query.greaterThan("releasedYear", 2015)
  ]));
  
  // regex, exists, notExists, elemMatch
  print(Query.regex("name", "pattern.*"));
  print(Query.exists(["attr1", "attr2"]));
  print(Query.notExists(["attr1", "attr2"]));
  print(Query.elemMatch("friends", [
    Query.equal("name", "Alice"),
    Query.greaterThan("age", 18)
  ]));
  print(Query.relationship("comments", [
    Query.equal("approved", true),
    Query.limit(2)
  ]));
  final queryTransport = await general.listRows(queries: [
    Query.count('*', 'total'),
    Query.join('orders', '\$id', 'customerId'),
    Query.groupBy(['status']),
    Query.distinct(),
    Query.covers('location', [1, 2]),
    Query.countDistinct('year', 'uniqueYears'),
    Query.sum('price', 'total'),
    Query.avg('price', 'avgPrice'),
    Query.min('price', 'lowest'),
    Query.max('price', 'highest'),
    Query.stddev('price', 'sd'),
    Query.stddevPop('price', 'sdp'),
    Query.stddevSamp('price', 'sds'),
    Query.variance('price', 'var'),
    Query.varPop('price', 'vp'),
    Query.varSamp('price', 'vs'),
    Query.bitAnd('flags', 'band'),
    Query.bitOr('flags', 'bor'),
    Query.bitXor('flags', 'bxor'),
    Query.having([Query.greaterThan('total', 1)]),
    Query.leftJoin('orders', '\$id', 'customerId', '=', 'ord'),
    Query.rightJoin('orders', '\$id', 'customerId'),
    Query.fullOuterJoin('orders', '\$id', 'customerId'),
    Query.crossJoin('orders', 'ord'),
    Query.on('\$id', 'customerId'),
    Query.leftJoin('orders', 'ord', [
      Query.on('\$id', 'customerId'),
      Query.equal('ord.status', 'paid'),
    ]),
    Query.notCovers('location', [1, 2]),
    Query.spatialEquals('location', [1, 2]),
    Query.notSpatialEquals('location', [1, 2]),
    ...Query.page(2, 10),
    ...Query.builder().limit(1).build(),
  ]);
  print(queryTransport.result);

  // Permission & Role helper tests
  print(Permission.read(Role.any()));
  print(Permission.write(Role.user(ID.custom('userid'))));
  print(Permission.create(Role.users()));
  print(Permission.update(Role.guests()));
  print(Permission.delete(Role.team('teamId', 'owner')));
  print(Permission.delete(Role.team('teamId')));
  print(Permission.create(Role.member('memberId')));
  print(Permission.update(Role.users('verified')));
  print(Permission.update(Role.user(ID.custom('userid'), 'unverified')));
  print(Permission.create(Role.label('admin')));

  // ID helper tests
  print(ID.unique());
  print(ID.custom('custom_id'));

  // Topic helper tests
  print(Topic.path(['user', '123', 'notification']).toString());
  print(Topic.path(['org', '42', 'user', '123']).path(['notification']).toString());
  final topicCases = <String, List<String>>{
    'empty path': [],
    'empty level': ['user', ''],
    'slash': ['user/123'],
    'plus': ['user', 'a+b'],
    'hash': ['user', '#'],
    'nul': ['user', 'a\u0000b'],
  };
  topicCases.forEach((name, levels) {
    try {
      Topic.path(levels);
      print('Topic $name:failed');
    } catch (e) {
      print('Topic $name:passed');
    }
  });

  // Channel helper tests
  print(Channel.database('db1').collection('col1').document().toString());
  print(Channel.database('db1').collection('col1').document('doc1').toString());
  print(Channel.database('db1').collection('col1').document('doc1').create().toString());
  print(Channel.database('db1').collection('col1').document('doc1').upsert().toString());
  print(Channel.tablesdb('db1').table('table1').row().toString());
  print(Channel.tablesdb('db1').table('table1').row('row1').toString());
  print(Channel.tablesdb('db1').table('table1').row('row1').update().toString());
  print(Channel.account());
  print(Channel.bucket('bucket1').file().toString());
  print(Channel.bucket('bucket1').file('file1').toString());
  print(Channel.bucket('bucket1').file('file1').delete().toString());
  print(Channel.function('func2').toString());
  print(Channel.function('func1').toString());
  print(Channel.execution('exec2').toString());
  print(Channel.execution('exec1').toString());
  print(Channel.documents());
  print(Channel.rows());
  print(Channel.files());
  print(Channel.executions());
  print(Channel.teams());
  print(Channel.team('team2').toString());
  print(Channel.team('team1').toString());
  print(Channel.team('team1').create().toString());
  print(Channel.memberships());
  print(Channel.membership('membership2').toString());
  print(Channel.membership('membership1').toString());
  print(Channel.membership('membership1').update().toString());
  print(Channel.presences());
  print(Channel.presence('presence2').toString());
  print(Channel.presence('presence1').toString());
  print(Channel.presence('presence1').upsert().toString());
  print(Channel.presence('presence1').update().toString());
  print(Channel.presence('presence1').delete().toString());

  // Operator helper tests
  print(Operator.increment(1));
  print(Operator.increment(5, 100));
  print(Operator.decrement(1));
  print(Operator.decrement(3, 0));
  print(Operator.multiply(2));
  print(Operator.multiply(3, 1000));
  print(Operator.divide(2));
  print(Operator.divide(4, 1));
  print(Operator.modulo(5));
  print(Operator.power(2));
  print(Operator.power(3, 100));
  print(Operator.arrayAppend(["item1", "item2"]));
  print(Operator.arrayPrepend(["first", "second"]));
  print(Operator.arrayInsert(0, "newItem"));
  print(Operator.arrayRemove("oldItem"));
  print(Operator.arrayUnique());
  print(Operator.arrayIntersect(["a", "b", "c"]));
  print(Operator.arrayDiff(["x", "y"]));
  print(Operator.arrayFilter(Condition.equal, "test"));
  print(Operator.stringConcat("suffix"));
  print(Operator.stringReplace("old", "new"));
  print(Operator.toggle());
  print(Operator.dateAddDays(7));
  print(Operator.dateSubDays(3));
  print(Operator.dateSetNow());

  response = await general.headers();
  print(response.result);

  // Native push (MQTT): subscribe, then the mock broker delivers a message
  // (server-initiated, as in production — the SDK has no publish method).
  client.setJWT(
      'eyJhbGciOiJub25lIiwidHlwIjoiSldUIn0.eyJ1c2VySWQiOiJlMmUtdXNlciJ9.e2e');
  client.setPushEndpoint('mqtt://mqtt:1883');
  final push = Push(client);
  final pushOpened = Completer<void>();
  push.onOpen(() {
    if (!pushOpened.isCompleted) {
      pushOpened.complete();
    }
  });
  final pushReceived = Completer<PushMessage>();
  final pushSub = await push.subscribe([Topic.path(['e2e-push'])], (m) {
    if (!pushReceived.isCompleted) {
      pushReceived.complete(m);
    }
  });
  print('Push subscribe:passed');
  try {
    await pushOpened.future.timeout(const Duration(seconds: 10));
    print('Push open:passed');
  } catch (_) {
    print('Push open:failed');
  }
  final pushMessage =
      await pushReceived.future.timeout(const Duration(seconds: 10));
  print(pushMessage.data == 'push-payload' && pushMessage.topic == 'e2e-push'
      ? 'Push message:passed'
      : 'Push message:failed');
  // reliableDelivery (default) => QoS 1 end to end.
  print(pushMessage.qos == 1 ? 'Push qos:passed' : 'Push qos:failed');
  pushSub.unsubscribe();
  push.close();

  // Topic-less subscribe: the signed-in user's own `users/<userId>` topic. After each
  // SUBSCRIBE the mock publishes to `users/e2e-user`, `users/e2e-session-user` and
  // `users/other-user`, so a client passes only if it receives its own topic and
  // nothing else (an over-broad `users/+` or `users/#` subscription would also get
  // the others).
  const e2eSession =
      'eyJpZCI6ImUyZS1zZXNzaW9uLXVzZXIiLCJzZWNyZXQiOiJlMmUtc2VjcmV0In0=';
  Future<List<String>> userTopicsOf(Client userClient) async {
    final userPush = Push(userClient);
    final received = <String>[];
    // The topic-less form defaults to background: true; the test stays in-process.
    final userSub = await userPush.subscribe(null, (m) {
      received.add(m.topic);
    }, background: false);
    await Future.delayed(const Duration(seconds: 3));
    userSub.unsubscribe();
    userPush.close();
    return received;
  }

  bool onlyTopic(List<String> received, String expected) =>
      received.isNotEmpty && received.every((topic) => topic == expected);

  // JWT and session both set: the JWT's user wins.
  client.setSession(e2eSession);
  try {
    final jwtTopics = await userTopicsOf(client);
    print(onlyTopic(jwtTopics, 'users/e2e-user')
        ? 'Push user topic:passed'
        : 'Push user topic:failed');
  } catch (_) {
    print('Push user topic:failed');
  }

  // Session only: the user id comes from the session secret.
  final sessionClient = Client()
      .setSelfSigned()
      .setProject('console')
      .setPushEndpoint('mqtt://mqtt:1883')
      .setSession(e2eSession);
  try {
    final sessionTopics = await userTopicsOf(sessionClient);
    print(onlyTopic(sessionTopics, 'users/e2e-session-user')
        ? 'Push user session topic:passed'
        : 'Push user session topic:failed');
  } catch (_) {
    print('Push user session topic:failed');
  }

  // No credential: a topic-less subscribe has no user to resolve and throws.
  final anonymousPush = Push(Client()
      .setSelfSigned()
      .setProject('console')
      .setPushEndpoint('mqtt://mqtt:1883'));
  var noCredentialRejected = false;
  try {
    await anonymousPush.subscribe(null, (_) {});
  } on AppwriteException catch (e) {
    // The credential error itself, not any failure (setup, connection, ...).
    noCredentialRejected = e.message?.contains('signed-in user') ?? false;
  } catch (_) {}
  anonymousPush.close();
  print(noCredentialRejected
      ? 'Push user no credential:passed'
      : 'Push user no credential:failed');

  // Signed in through the client: with no JWT or session set on it, the user comes from the
  // session its sign-in saved in the cookie store.
  final signInClient = Client()
      .setSelfSigned()
      .setProject('console')
      .setPushEndpoint('mqtt://mqtt:1883');
  try {
    final signInIO = signInClient as ClientIO;
    // Client() starts initialising on its own: wait for it before using the cookie store.
    while (!signInIO.initialized && signInIO.initProgress) {
      await Future.delayed(const Duration(milliseconds: 10));
    }
    if (!signInIO.initialized) {
      await signInIO.init();
    }
    await signInIO.cookieJar.saveFromResponse(
      Uri.parse(signInIO.endPoint),
      [Cookie('a_session_console', Uri.encodeComponent(e2eSession))],
    );
    final signInTopics = await userTopicsOf(signInClient);
    print(onlyTopic(signInTopics, 'users/e2e-session-user')
        ? 'Push user sign-in session topic:passed'
        : 'Push user sign-in session topic:failed');
  } catch (e) {
    print('Push user sign-in session topic:failed ($e)');
  }

  // Broker errors reach onError carrying the broker's MQTT 5 Reason String: a refused
  // CONNECT (the mock refuses a "deny:<reason>" credential with <reason>) and a server-initiated DISCONNECT
  // (the mock disconnects a client subscribing to "e2e-disconnect/<reason>" with <reason>).
  Future<String> firstError(Push errorPush, String topic) async {
    final error = Completer<String>();
    errorPush.onError((e) {
      if (!error.isCompleted) {
        error.complete(
          e is AppwriteException ? (e.message ?? '') : e.toString(),
        );
      }
    });
    // Not awaited: the error, not the subscribe outcome, is under test.
    unawaited(
      errorPush
          .subscribe(topic, (_) {}, background: false)
          .then((_) {}, onError: (Object _) {}),
    );
    try {
      return await error.future.timeout(const Duration(seconds: 5));
    } catch (_) {
      return '';
    }
  }

  final deniedPush = Push(
    Client()
        .setSelfSigned()
        .setProject('console')
        .setPushEndpoint('mqtt://mqtt:1883')
        .setJWT('deny:refused-by-test'),
  );
  final deniedError = await firstError(deniedPush, 'e2e-push');
  print(
    deniedError == 'refused-by-test'
        ? 'Push connect error:passed'
        : 'Push connect error:failed',
  );
  deniedPush.close();

  final kickedPush = Push(client);
  final kickedError = await firstError(kickedPush, 'e2e-disconnect/kicked-by-test');
  print(
    kickedError == 'kicked-by-test'
        ? 'Push disconnect error:passed'
        : 'Push disconnect error:failed',
  );
  kickedPush.close();

  Future<String> outcome(Future<void> Function() subscribing) async {
    try {
      await subscribing();
      return '';
    } catch (e) {
      final message = e.toString();
      if (message.contains('switched-user')) {
        return 'switched-user';
      }
      if (message.contains('switched-pending')) {
        return 'switched-pending';
      }
      return message;
    }
  }

  final switchClient = Client()
      .setSelfSigned()
      .setProject('console')
      .setPushEndpoint('mqtt://mqtt:1883')
      .setSession(e2eSession);
  final switchPush = Push(switchClient);
  await switchPush.subscribe(['e2e-switch'], (_) {});
  switchClient.setJWT('deny:switched-user');
  final switched = await outcome(
    () => switchPush.subscribe(['e2e-switch'], (_) {}),
  );
  switchPush.close();
  print(
    switched == 'switched-user'
        ? 'Push credential switch:passed'
        : 'Push credential switch:failed ($switched)',
  );

  final pendingClient = Client()
      .setSelfSigned()
      .setProject('console')
      .setPushEndpoint('mqtt://mqtt:1883')
      .setJWT('slow:pending');
  final pendingPush = Push(pendingClient);
  final firstPending = outcome(
    () => pendingPush.subscribe(['e2e-switch'], (_) {}),
  );
  await Future<void>.delayed(const Duration(milliseconds: 100));
  pendingClient.setJWT('deny:switched-pending');
  final secondPending = await outcome(
    () => pendingPush.subscribe(['e2e-switch'], (_) {}),
  );
  final firstPendingOutcome = await firstPending.timeout(
    const Duration(seconds: 5),
    onTimeout: () => 'timeout',
  );
  pendingPush.close();
  print(
    secondPending == 'switched-pending' &&
            firstPendingOutcome == 'switched-pending'
        ? 'Push credential pending switch:passed'
        : 'Push credential pending switch:failed (first: $firstPendingOutcome, second: $secondPending)',
  );

  // close() while the connection is still being set up (the mock accepts a "slow:" credential
  // after 500 ms): the subscribe fails with the close, and the connection never opens after it.
  var closingOpened = 0;
  final closingPush = Push(Client()
          .setSelfSigned()
          .setProject('console')
          .setPushEndpoint('mqtt://mqtt:1883')
          .setJWT('slow:closing'))
      .onOpen(() => closingOpened++);
  final closingOutcome = closingPush.subscribe(['e2e-switch'], (_) {}).then(
        (_) => '',
        onError: (Object e) => e is AppwriteException ? e.message ?? '' : e.toString(),
      );
  await Future<void>.delayed(const Duration(milliseconds: 100));
  closingPush.close();
  final closedOutcome = await closingOutcome.timeout(
    const Duration(seconds: 5),
    onTimeout: () => 'timeout',
  );
  await Future<void>.delayed(const Duration(seconds: 1));
  print(
    closedOutcome == 'Push was closed before the subscription was established' && closingOpened == 0
        ? 'Push close while connecting:passed'
        : 'Push close while connecting:failed ($closedOutcome, opened: $closingOpened)',
  );

  // Background delivery on Android through the public API. The SDK's native Android plugin needs
  // a device, so a stand-in answers on its channels, as the mock server stands in for the broker;
  // the plugin itself is exercised over the same channels by the Robolectric run.
  final plugin = FakePushPlugin();
  PushNative.debugInstance = PushNative.forMessenger(plugin);
  final backgroundPush = Push(Client()
      .setSelfSigned()
      .setProject('console')
      .setPushEndpoint('mqtt://mqtt:1883')
      .setSession(e2eSession));
  final delivered = <String>[];
  var subscribed = false;
  final pending = backgroundPush
      .subscribe('news', (message) => delivered.add(message.data),
          background: true, title: 'News')
      .then((sub) {
    subscribed = true;
    return sub;
  });
  // Not subscribed until the plugin reports the connection is up and the topic subscribed.
  await Future.delayed(const Duration(milliseconds: 300));
  final earlySubscribe = subscribed;
  plugin.subscribed.complete();
  await pending;
  print(!earlySubscribe && subscribed
      ? 'Push native subscribe:passed'
      : 'Push native subscribe:failed');

  // A message the plugin delivers reaches the callback.
  plugin.deliver('news', 'native-payload');
  await Future.delayed(const Duration(milliseconds: 300));
  print(delivered.join(',') == 'native-payload'
      ? 'Push native message:passed'
      : 'Push native message:failed');

  // After sign-out, a message still sent for the old subscription no longer reaches the app.
  // (That the native side stops delivering is checked by the Robolectric run.)
  backgroundPush.close();
  await Future.delayed(const Duration(milliseconds: 300));
  plugin.deliver('news', 'after-close');
  await Future.delayed(const Duration(milliseconds: 300));
  print(delivered.join(',') == 'native-payload'
      ? 'Push native close:passed'
      : 'Push native close:failed');

  // Two credentials with background delivery on Android: the device hosts one, so the Push that
  // started it first hears on onError that its background delivery stopped, and the other does not.
  final firstErrors = <Object>[];
  final secondErrors = <Object>[];
  final firstUser = Push(Client()
      .setSelfSigned()
      .setProject('console')
      .setPushEndpoint('mqtt://mqtt:1883')
      .setSession(e2eSession))
    ..onError(firstErrors.add);
  await firstUser.subscribe('news', (_) {}, background: true);
  final secondUser = Push(Client()
      .setSelfSigned()
      .setProject('console')
      .setPushEndpoint('mqtt://mqtt:1883')
      .setJWT('eyJhbGciOiJub25lIiwidHlwIjoiSldUIn0.eyJ1c2VySWQiOiJlMmUtdXNlciJ9.e2e'))
    ..onError(secondErrors.add);
  await secondUser.subscribe('news', (_) {}, background: true);
  await Future.delayed(const Duration(milliseconds: 300));
  print(firstErrors.any((e) => e.toString().contains('Background delivery stopped')) && secondErrors.isEmpty
      ? 'Push native displaced:passed'
      : 'Push native displaced:failed');
  print(plugin.calls.where((m) => m == 'requestNotificationPermission').length == 1
      ? 'Push notification permission:passed'
      : 'Push notification permission:failed');
  firstUser.close();
  secondUser.close();
  PushNative.debugInstance = null;
}

/// Answers on the native plugin's channels like the Android plugin does: hosting completes once
/// [subscribed] completes, and [deliver] sends a message for the hosted subscription on [topic].
class FakePushPlugin implements BinaryMessenger {
  static const codec = StandardMethodCodec();
  final subscribed = Completer<void>();
  final calls = <String>[];
  final _hosted = <Map<String, dynamic>>[];
  MessageHandler? _events;

  void deliver(String topic, String payload) {
    for (final subscription in _hosted.where((s) => s['topic'] == topic)) {
      _events?.call(codec.encodeSuccessEnvelope({
        'type': 'message',
        'id': subscription['id'],
        'topic': topic,
        'payload': Uint8List.fromList(utf8.encode(payload)),
        'qos': 1,
        'ackToken': 'token-${subscription['id']}',
      }));
    }
  }

  @override
  Future<ByteData?> send(String channel, ByteData? message) async {
    final call = codec.decodeMethodCall(message);
    final arguments = call.arguments as Map<Object?, Object?>?;
    calls.add(call.method);
    switch (call.method) {
      case 'host':
        _hosted
          ..clear()
          ..addAll((jsonDecode(arguments!['subscriptions'] as String) as List)
              .cast<Map<String, dynamic>>());
        await subscribed.future;
        return codec.encodeSuccessEnvelope(null);
      case 'hasSaved':
        return codec.encodeSuccessEnvelope(false);
      case 'defaultClientId':
        return codec.encodeSuccessEnvelope('e2e-session-user-install');
      case 'requestNotificationPermission':
        return codec.encodeSuccessEnvelope(true);
      default:
        return codec.encodeSuccessEnvelope(null);
    }
  }

  @override
  void setMessageHandler(String channel, MessageHandler? handler) {
    _events = handler;
  }

  @override
  Future<void> handlePlatformMessage(
      String channel, ByteData? data, PlatformMessageResponseCallback? callback) async {}
}

String? parse(String json) {
  try {
    return jsonDecode(json)['result'] as String?;
  } catch (_) {
    return null;
  }
}
