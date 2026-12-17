import 'dart:convert';
import 'dart:io';

import 'package:packageName/enums.dart';
import 'package:packageName/models.dart';
import 'package:packageName/packageName.dart';
import 'package:packageName/src/input_file.dart';

void main() async {
  Client client = Client().setSelfSigned();
  Foo foo = Foo(client);
  Bar bar = Bar(client);
  General general = General(client);

  client.addHeader('Origin', 'http://localhost');
  client.setSelfSigned();

  print('\nTest Started');
  final sdkHeaders = client.getHeaders();
  print("x-sdk-name: ${sdkHeaders['x-sdk-name']}; x-sdk-platform: ${sdkHeaders['x-sdk-platform']}; x-sdk-language: ${sdkHeaders['x-sdk-language']}; x-sdk-version: ${sdkHeaders['x-sdk-version']}");

  // Ping pong test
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

  response = await bar.get(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  response = await bar.post(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  response = await bar.put(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  response = await bar.patch(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  response = await bar.delete(xrequired: 'string', xdefault: 123, z: ['string in array']);
  print(response.result);

  // General Tests

  // A redirect is reported as an error, not followed with the API key.
  try {
    await general.redirect();
    throw StateError('A redirect was followed');
  } on AppwriteException catch (e) {
    print('${e.code}:${e.message}');
  }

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

  await general.empty();

  final url = await general.oauth2(
      clientId: 'clientId',
      scopes: ['test'],
      state: '123456',
      success: 'https://localhost',
      failure: 'https://localhost'
  );
  print(url);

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
}

String? parse(String json) {
  try {
    return jsonDecode(json)['result'] as String?;
  } catch (_) {
    return null;
  }
}
