import { Client, General, Models, Streams, type StreamEvent } from 'package-name';

// Nullable request params accept null under strict mode, in both call styles.
const general = new General(new Client());
void general.nullable({ required: 'required', nullable: null, optionalNullable: null, nullableInteger: null });
void general.nullable('required', null, null, undefined, null);

// A stream method returns an async generator of events, and the data of the last one reads as its model.
async function readStream(): Promise<Models.Mock | undefined> {
    let result: Models.Mock | undefined;
    const stream: AsyncGenerator<StreamEvent> = new Streams(new Client()).create({ mode: 'events' });
    for await (const event of stream) {
        result = event.data;
    }
    return result;
}
void readStream;
