// Review executable regions outside known function bodies. Argument: output JSON.
// @category Shine
public class FindUnregisteredFunctions extends AuditFunctionBoundaries {
    @Override protected String scope() { return "unregistered"; }
}
