#!/bin/sh
# Runs Reference.java (FreeMarker 2.3.32, Keycloak's configuration) on stdin cases inside the Keycloak 26.5.3 image, so
# the JVM (OpenJDK 21), default locale (en_US), time zone (UTC) and every jar (freemarker-2.3.32, Jackson) are
# Keycloak's own. The image has no javac: the class is compiled here against jars copied out of it. The repository is
# mounted read-only at /work, and a case's "dir" is relative to it. Upstream's test models that render cases
# instantiate with ?new (TransformHashWrapper and the classes it needs, NewTestModel) are compiled with it, verbatim
# from upstream/src/test/java, as are OverloadedMethods2 (with the models it returns and the method-sorting
# DefaultObjectWrapperInc2003020 / Desc2003020 an object_wrapper setting names) for OverloadedMethods2Model.java.
set -e
cd "$(dirname "$0")"
IMAGE=quay.io/keycloak/keycloak:26.5.3
LIB=/opt/keycloak/lib/lib/main
JARS="org.freemarker.freemarker-2.3.32.jar com.fasterxml.jackson.core.jackson-databind-2.19.2.jar
  com.fasterxml.jackson.core.jackson-core-2.19.2.jar com.fasterxml.jackson.core.jackson-annotations-2.19.2.jar"
mkdir -p target/lib target/classes
for jar in $JARS; do
  if [ ! -f "target/lib/$jar" ]; then
    docker create --name freemarker-reference-extract $IMAGE >/dev/null
    for j in $JARS; do docker cp "freemarker-reference-extract:$LIB/$j" target/lib/ >/dev/null; done
    docker rm freemarker-reference-extract >/dev/null
    break
  fi
done
cp=$(for j in $JARS; do printf 'target/lib/%s:' "$j"; done)
MODELS=../upstream/src/test/java/freemarker/test/templatesuite/models
BEANS=../upstream/src/test/java/freemarker/ext/beans
javac --release 21 -nowarn -cp "$cp" -d target/classes Reference.java $MODELS/TransformHashWrapper.java \
  $MODELS/TransformMethodWrapper1.java $MODELS/TransformMethodWrapper2.java $MODELS/TransformModel1.java \
  $MODELS/NewTestModel.java OverloadedMethods2Model.java $MODELS/OverloadedMethods2.java \
  $MODELS/NumberAndStringModel.java $MODELS/HashAndScalarModel.java $MODELS/BooleanAndScalarModel.java \
  $MODELS/AllTemplateModels.java ../upstream/src/test/java/freemarker/test/utility/TestUtil.java \
  $BEANS/RationalNumber.java $BEANS/AlphabeticalMethodSorter.java \
  $BEANS/DefaultObjectWrapperWithSortedMethods.java $BEANS/DefaultObjectWrapperInc2003020.java \
  $BEANS/DefaultObjectWrapperDesc2003020.java
cp_in=$(for j in $JARS; do printf '%s/%s:' "$LIB" "$j"; done)
exec docker run --rm -i -v "$PWD/target/classes":/reference:ro -v "$PWD/..":/work:ro --entrypoint java \
  $IMAGE -Dorg.freemarker.loggerLibrary=none -cp "/reference:$cp_in" Reference /work
