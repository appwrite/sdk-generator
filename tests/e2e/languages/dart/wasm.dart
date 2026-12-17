import 'dart:convert';

import 'package:packageName/models.dart';
import 'package:packageName/packageName.dart';

// Runs the SDK compiled with `dart compile wasm`, so it takes the browser client.
void main() async {
  final client = Client();
  final foo = Foo(client);
  final bar = Bar(client);

  print('\nTest Started');
  final sdkHeaders = client.getHeaders();
  print("x-sdk-name: ${sdkHeaders['x-sdk-name']}; x-sdk-platform: ${sdkHeaders['x-sdk-platform']}; x-sdk-language: ${sdkHeaders['x-sdk-language']}; x-sdk-version: ${sdkHeaders['x-sdk-version']}");

  client.setProject('123456');
  print(jsonDecode(await client.ping())['result']);
  client.setProject('console');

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
}
