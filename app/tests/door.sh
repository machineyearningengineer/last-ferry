# The same module map and SDK linkage used by app/build.mjs, without a Rust build.
kit=$work/FerryDoor.framework
mkdir -p "$kit/Headers" "$kit/Modules"
cp door/ferry.h "$kit/Headers/FerryDoor.h"
cp door/ComicArchive.h "$kit/Headers/"
cp door/module.modulemap "$kit/Modules/"
