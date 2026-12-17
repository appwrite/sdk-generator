package io.appwrite;

import io.appwrite.coroutines.CoroutineCallback;
import io.appwrite.exceptions.AppwriteException;
import io.appwrite.models.InputFile;
import io.appwrite.models.Profile;
import io.appwrite.models.StreamEvent;
import io.appwrite.services.General;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import kotlin.Unit;
import kotlin.coroutines.intrinsics.IntrinsicsKt;
import kotlinx.coroutines.flow.Flow;

public final class JavaInterop {
    private JavaInterop() {
    }

    public static List<String> run(General general, String file) throws Exception {
        List<String> lines = new ArrayList<>();

        lines.add(ID.unique());
        lines.add(Permission.read(Role.any()));
        lines.add(Query.limit(1));
        lines.add(Query.count());
        lines.add(Operator.increment());
        lines.add(Operator.increment(5));

        try {
            general.validatePath("0", "", new CoroutineCallback<>((result, error) -> {
            }));
            lines.add("Empty path parameter was accepted");
        } catch (AppwriteException e) {
            lines.add(e.getMessage());
        }

        CompletableFuture<Profile<?>> profile = new CompletableFuture<>();
        try {
            Object returned = general.uploadGeneric(InputFile.fromPath(file), Map.class, new CoroutineCallback<>((result, error) -> {
                if (error != null) {
                    profile.completeExceptionally(error);
                } else {
                    profile.complete(result);
                }
            }));
            if (returned != IntrinsicsKt.getCOROUTINE_SUSPENDED()) {
                profile.complete((Profile<?>) returned);
            }
        } catch (AppwriteException e) {
            profile.completeExceptionally(e);
        }
        Map<?, ?> data = (Map<?, ?>) profile.get(30, TimeUnit.SECONDS).getPrefs().getData();
        lines.add((String) data.get("result"));

        return lines;
    }

    public static List<String> stream(Flow<StreamEvent> stream) throws Exception {
        List<String> names = new ArrayList<>();
        CompletableFuture<List<String>> collected = new CompletableFuture<>();

        Object returned = stream.collect(
            (event, continuation) -> {
                names.add(event.getName());
                return Unit.INSTANCE;
            },
            new CoroutineCallback<>((result, error) -> {
                if (error != null) {
                    collected.completeExceptionally(error);
                } else {
                    collected.complete(names);
                }
            })
        );
        if (returned != IntrinsicsKt.getCOROUTINE_SUSPENDED()) {
            collected.complete(names);
        }

        return collected.get(30, TimeUnit.SECONDS);
    }
}
