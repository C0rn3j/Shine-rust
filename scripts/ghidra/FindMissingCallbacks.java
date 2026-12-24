// Find code pointers and references without entry functions. Argument: output JSON.
// @category Shine
public class FindMissingCallbacks extends AuditFunctionBoundaries {
    @Override protected String scope() { return "callbacks"; }
}
