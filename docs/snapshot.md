# CPU snapshot format v1

The little-endian byte stream carries the committed state of one World.
All floats are IEEE 754 bits (f32/f64 as indicated). All IDs/counts are u64
on disk and checked against the receiving platform's usize. No padding.

- Header (73 bytes): magic/version `57 4f 52 4d 01 00 00 00`, dt f32,
  gravity 3 f32, restitution threshold f32, contact tolerance f32,
  impact budget u64, fair-zero-time flag u8 (0 or 1), next body ID u64,
  next plane ID u64, body count u64, plane count u64.
- Body records (84 bytes each, ascending live ID): ID u64, center 3 f32,
  velocity 3 f32, radius f32, inverse mass f32, restitution f32, friction f32,
  gravity scale f32, pending force 3 f64, membership u32, filter u32.
- Plane records (72 bytes each, ascending live ID): ID u64, point 3 f64,
  normalized normal 3 f64, restitution f32, friction f32, membership u32,
  filter u32.

Decoder checks lengths before allocation, rejects duplicates/out-of-order IDs,
invalid counters, invalid physical values, malformed normals and trailing bytes.
Plane normals retain their exact stored bits rather than being normalized twice.
Static sphere velocity and force must be zero, gravity scale one.
The format is not a checksum or authentication protocol. A byte change that
still describes a valid scene is not detected. Apply your own file size and
trust limits; do not promise compatible replay across builds or architectures.
Scratch buffers are excluded. Loading creates a new timeline, with unchanged
IDs valid for entities present in the snapshot, but handles from future
branches must not be mixed with the restored world.

Use `from_snapshot_bytes_with_limits` to cap live bodies/planes before allocation.
The default loader has no additional application-specific collider cap. The
counts cannot exceed the corresponding allocation counters. Exhaustive one-bit
mutations and 2,048 seeded mixed random/mutated inputs are part of regression
testing; passing them is not a general fuzzer or security certification.
