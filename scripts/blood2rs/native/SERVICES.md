# Lowering scoped services

This is the design for service execution, not a claim that every case below is supported. The existing open-template trait output is not a concrete provider proof.

## Representation and evidence

* A non-ambient service is a Rust trait identified by its compiler definition identity. An operation is identified by the owning service and compiler member slot, never by its final source segment alone. Its trait signature uses the checked parameter modes, result, borrow origins and failure alternatives.
* Open functions carry one explicit capability parameter per checked need, in contract order. A call evaluates its ordinary arguments in source order and passes only the capabilities selected by the checked call edges. Absent or ambiguous edges are errors, not opportunities for name lookup. Bundle needs flatten according to the compiler's expansion, not the spelling at the call site.
* A stateful layer is a single provider instance. Service-specific borrowing adapters may refer to that instance but must not split its state into independent copies. Use shared or exclusive borrows as required by checked access; if a shape needs a different safe representation, refuse it until that representation is implemented. Stateless layers require no state allocation or initialization. Default members reuse their checked body, but are selected only by the compiler's provider plan.
* `provide` introduces a lexical capability scope. Resolve the ordered wiring graph, expansions, dependencies and shadowing from the checked provider plan. Evaluate explicit argument expressions exactly once in the compiler-defined order. Instantiate selected providers at the checked activation points (do not assume every mentioned layer is eagerly instantiated). Keep state alive through the scope's last use and preserve cleanup on both normal and failure exits. A composed layer or bundle is ordered wiring, not a Rust tuple that independently initializes every provider it mentions.
* A borrowed operation result must be tied to its checked source (`from`), not indiscriminately to the provider. Failure rows map to typed `Result` variants with the checked route; neither errors nor cleanup may be silently swallowed. A scoped capability captured by a closure may not outlive the provider. `shareable` requires the compiler's capture and concurrency proof as well as a safe Rust representation, not just a `Send + Sync` annotation.
* Foreign/ambient operations require separately verified host adapters. A service spelling must never grant ambient authority or select an FFI symbol.

Join Surface, Contract, typed, checked and Access data at their existing scope and identity boundaries. Refuse duplicate, contradictory, incomplete or absent data at the affected source span. Implement in stages: exact open operation calls and need forwarding, then concrete scoped wiring and state; test both runtime behavior and mutations of the evidence at each step.

`tests/host_runtime_compare.sh` compares the pinned Blood host with the existing
Heme runtime over argument and environment lookups, nested environment layers,
bounded input, binary streams, and file reads/writes. This tests the runtime
adapters, not the converter's authority to select them.
