//! `freemarker.test.templatesuite.models.OverloadedMethods2` and the models its getters return, for the
//! `overloaded-methods-2-*` template-suite cases. The class's public methods with their Java signatures, return types
//! and bodies, introspected in the order `AlphabeticalMethodSorter` gives them (`Method.toString()` ascending, or
//! descending for the `*Desc*` wrappers, then added to their `OverloadedMethods` from the last to the first), which
//! pre-2.3.21 overload resolution depends on.
//!
//! Not ported: `rational(int, int)`, which returns a `freemarker.ext.beans.RationalNumber` (a `Number` subclass that
//! `freemarker::beans` has no value for); no 2.3.20 template calls it.

use std::rc::Rc;

use freemarker::beans::{self, Bean, JClass, JavaMethod, JavaValue, java_to_string};
use freemarker::lexer::jquote;
use freemarker::model::*;
use freemarker::number::Number;
use freemarker::number::Number as N;

const CLASS: &str = "freemarker.test.templatesuite.models.OverloadedMethods2";
const MODELS: &str = "freemarker.test.templatesuite.models.";

fn string(s: impl Into<String>) -> JavaValue {
    JavaValue::String(s.into())
}

fn strings(items: &[&str]) -> Vec<JavaValue> {
    items.iter().map(|s| string(*s)).collect()
}

fn ints(items: &[i32]) -> Vec<JavaValue> {
    items.iter().map(|i| JavaValue::Number(Number::Int(*i))).collect()
}

fn arr(c: JClass) -> JClass {
    JClass::array_of(c)
}

fn host(name: &str) -> JClass {
    JClass::Host(name.to_string())
}

/// A body `"<parts[0]>" + a0 + "<parts[1]>" + a1 + ... + "<parts[n]>"`: each argument by `String.valueOf` (an array
/// argument as `TestUtil.arrayToString` prints it, a `List` as its `toString()`, which `TestUtil.listToString` gives
/// for the lists these methods get).
fn concat(parts: &'static [&'static str]) -> impl Fn(&[JavaValue]) -> ModelResult<JavaValue> + 'static {
    move |a| {
        let mut s = String::from(parts[0]);
        for (i, p) in parts[1..].iter().enumerate() {
            s.push_str(&java_to_string(&a[i])?);
            s.push_str(p);
        }
        Ok(string(s))
    }
}

/// `"<prefix>" + i + " " + i.getClass().getName()`.
fn with_class(prefix: &'static str) -> impl Fn(&[JavaValue]) -> ModelResult<JavaValue> + 'static {
    move |a| Ok(string(format!("{prefix}{} {}", java_to_string(&a[0])?, a[0].class().name())))
}

/// `"<head>" + StringUtil.jQuote(s) + "<mid>" + TestUtil.arrayToString(xs) + ")"`.
fn quoted(head: &'static str, mid: &'static str) -> impl Fn(&[JavaValue]) -> ModelResult<JavaValue> + 'static {
    move |a| {
        let s = match &a[0] {
            JavaValue::Null => "null".to_string(),
            v => jquote(&java_to_string(v)?),
        };
        Ok(string(format!("{head}{s}{mid}{})", java_to_string(&a[1])?)))
    }
}

/// `OverloadedMethods2`, its methods introspected in `Method.toString()` order (descending if `desc`).
pub fn overloaded_methods_2(desc: bool) -> Model {
    use JClass::*;
    let s = || JClass::String;
    let mut b = Bean::new(CLASS, format!("{CLASS}@0"));
    // A public method returning String.
    let m = |b: Bean, name: &str, params: &[JClass], varargs: bool, body: Box<dyn Fn(&[JavaValue]) -> _>| {
        b.method(name, params, varargs, JClass::String, move |a| body(a))
    };
    macro_rules! def {
        ($name:literal, [$($p:expr),*], $parts:expr) => {
            b = m(b, $name, &[$($p),*], false, Box::new(concat($parts)));
        };
        (varargs $name:literal, [$($p:expr),*], $parts:expr) => {
            b = m(b, $name, &[$($p),*], true, Box::new(concat($parts)));
        };
    }

    b = m(
        b,
        "mVarargs",
        &[arr(s())],
        true,
        Box::new(|a| {
            let JavaValue::Array(_, items) = &a[0] else { panic!("not an array") };
            let mut sb = std::string::String::new();
            for i in items {
                sb.push_str(&java_to_string(i)?);
            }
            Ok(string(format!("mVarargs(String... a1 = {sb})")))
        }),
    );
    b = b.method("bigInteger", &[BigDecimal], false, BigInteger, |a| match &a[0] {
        JavaValue::Number(N::BigDecimal(d)) => Ok(JavaValue::Number(N::BigInteger(d.to_big_integer()))),
        _ => Err(ModelError::unchecked("java.lang.NullPointerException", "")),
    });
    def!(varargs "mVarargs", [File, arr(s())], &["mVarargs(File a1, String... a2)"]);
    b = b.method("getNnS", &[s()], false, host(&format!("{MODELS}NumberAndStringModel")), |a| {
        Ok(JavaValue::Model(Rc::new(NumberAndStringModel(match &a[0] {
            JavaValue::Null => None,
            v => Some(java_to_string(v)?),
        }))))
    });
    def!("mNull1", [s()], &["mNull1(String a1 = ", ")"]);
    def!("mNull1", [PrimInt], &["mNull1(int a1 = ", ")"]);
    def!("mNull2", [s()], &["mNull2(String a1 = ", ")"]);
    def!("mNull2", [Object], &["mNull2(Object a1 = ", ")"]);
    def!("mSpecificity", [Object, s()], &["mSpecificity(Object a1, String a2)"]);
    def!("mSpecificity", [s(), Object], &["mSpecificity(String a1, Object a2)"]);
    def!("mChar", [PrimChar], &["mChar(char a1 = ", ")"]);
    def!("mChar", [Character], &["mChar(Character a1 = ", ")"]);
    def!("mBoolean", [PrimBoolean], &["mBoolean(boolean a1 = ", ")"]);
    def!("mBoolean", [Boolean], &["mBoolean(Boolean a1 = ", ")"]);
    b = b.method("mIntNonOverloaded", &[PrimInt], false, PrimInt, |a| Ok(a[0].clone()));
    def!("mIntPrimVSBoxed", [PrimInt], &["mIntPrimVSBoxed(int a1 = ", ")"]);
    def!("mIntPrimVSBoxed", [Integer], &["mIntPrimVSBoxed(Integer a1 = ", ")"]);
    def!("mNumPrimVSPrim", [PrimShort], &["mNumPrimVSPrim(short a1 = ", ")"]);
    def!("mNumPrimVSPrim", [PrimLong], &["mNumPrimVSPrim(long a1 = ", ")"]);
    def!("mNumBoxedVSBoxed", [Short], &["mNumBoxedVSBoxed(Short a1 = ", ")"]);
    def!("mNumBoxedVSBoxed", [Long], &["mNumBoxedVSBoxed(Long a1 = ", ")"]);
    def!("mNumUnambigous", [Short, PrimBoolean], &["mmNumUnambigous won't be called"]);
    def!("mNumUnambigous", [Integer], &["mNumUnambigous(Integer a1 = ", ")"]);
    def!("mNumBoxedAll", [Byte], &["mNumBoxedAll(Byte a1 = ", ")"]);
    def!("mNumBoxedAll", [Short], &["mNumBoxedAll(Short a1 = ", ")"]);
    def!("mNumBoxedAll", [Integer], &["mNumBoxedAll(Integer a1 = ", ")"]);
    def!("mNumBoxedAll", [Long], &["mNumBoxedAll(Long a1 = ", ")"]);
    def!("mNumBoxedAll", [Float], &["mNumBoxedAll(Float a1 = ", ")"]);
    def!("mNumBoxedAll", [Double], &["mNumBoxedAll(Double a1 = ", ")"]);
    def!("mNumBoxedAll", [BigInteger], &["mNumBoxedAll(BigInteger a1 = ", ")"]);
    def!("mNumBoxedAll", [BigDecimal], &["mNumBoxedAll(BigDecimal a1 = ", ")"]);
    def!("mNumPrimAll", [PrimByte], &["mNumPrimAll(byte a1 = ", ")"]);
    def!("mNumPrimAll", [PrimShort], &["mNumPrimAll(short a1 = ", ")"]);
    def!("mNumPrimAll", [PrimInt], &["mNumPrimAll(int a1 = ", ")"]);
    def!("mNumPrimAll", [PrimLong], &["mNumPrimAll(long a1 = ", ")"]);
    def!("mNumPrimAll", [PrimFloat], &["mNumPrimAll(float a1 = ", ")"]);
    def!("mNumPrimAll", [PrimDouble], &["mNumPrimAll(double a1 = ", ")"]);
    def!("mNumPrimAll", [BigInteger], &["mNumPrimAll(BigInteger a1 = ", ")"]);
    def!("mNumPrimAll", [BigDecimal], &["mNumPrimAll(BigDecimal a1 = ", ")"]);
    def!("mNumBoxedAll2nd", [Short], &["mNumBoxedAll2nd(Short a1 = ", ")"]);
    def!("mNumBoxedAll2nd", [Long], &["mNumBoxedAll2nd(Long a1 = ", ")"]);
    def!("mNumBoxedAll2nd", [Double], &["mNumBoxedAll2nd(Double a1 = ", ")"]);
    def!("mNumPrimAll2nd", [PrimShort], &["mNumPrimAll2nd(short a1 = ", ")"]);
    def!("mNumPrimAll2nd", [PrimLong], &["mNumPrimAll2nd(long a1 = ", ")"]);
    def!("mNumPrimAll2nd", [PrimDouble], &["mNumPrimAll2nd(double a1 = ", ")"]);
    def!("mNumPrimFallbackToNumber", [PrimLong], &["mNumPrimFallbackToNumber(long a1 = ", ")"]);
    def!("mNumPrimFallbackToNumber", [Number], &["mNumPrimFallbackToNumber(Number a1 = ", ")"]);
    def!("mNumPrimFallbackToNumber", [Object], &["mNumPrimFallbackToNumber(Object a1 = ", ")"]);
    def!("mNumBoxedFallbackToNumber", [Long], &["mNumBoxedFallbackToNumber(Long a1 = ", ")"]);
    def!("mNumBoxedFallbackToNumber", [Number], &["mNumBoxedFallbackToNumber(Number a1 = ", ")"]);
    def!("mNumBoxedFallbackToNumber", [Object], &["mNumBoxedFallbackToNumber(Object a1 = ", ")"]);
    def!("mDecimalLoss", [PrimInt], &["mDecimalLoss(int a1 = ", ")"]);
    def!("mDecimalLoss", [PrimDouble], &["mDecimalLoss(double a1 = ", ")"]);
    def!("mNumConversionLoses1", [PrimByte, Object, Object], &["byte ", "", ""]);
    def!("mNumConversionLoses1", [PrimDouble, Object, Object], &["double ", "", ""]);
    b = m(b, "mNumConversionLoses1", &[Number, s(), s()], false, Box::new(with_class("Number ")));
    def!("mNumConversionLoses2", [PrimInt, Object, Object], &["int ", "", ""]);
    def!("mNumConversionLoses2", [PrimLong, Object, Object], &["long ", "", ""]);
    b = m(b, "mNumConversionLoses2", &[Number, s(), s()], false, Box::new(with_class("Number ")));
    def!("mNumConversionLoses3", [PrimInt, Object, Object], &["int ", "", ""]);
    b = m(b, "mNumConversionLoses3", &[Serializable, s(), s()], false, Box::new(with_class("Serializable ")));
    def!("nIntAndLong", [PrimInt], &["nIntAndLong(int ", ")"]);
    def!("nIntAndLong", [PrimLong], &["nIntAndLong(long ", ")"]);
    def!("nIntAndShort", [PrimInt], &["nIntAndShort(int ", ")"]);
    def!("nIntAndShort", [PrimShort], &["nIntAndShort(short ", ")"]);
    def!("nLongAndShort", [PrimLong], &["nLongAndShort(long ", ")"]);
    def!("nLongAndShort", [PrimShort], &["nLongAndShort(short ", ")"]);
    b = m(b, "varargs1", &[s(), arr(PrimInt)], true, Box::new(quoted("varargs1(String s = ", ", int... xs = ")));
    b = m(b, "varargs1", &[s(), arr(PrimDouble)], true, Box::new(quoted("varargs1(String s = ", ", double... xs = ")));
    b = m(b, "varargs1", &[s(), arr(Object)], true, Box::new(quoted("varargs1(String s = ", ", Object... xs = ")));
    def!(varargs "varargs1", [Object, arr(Object)], &["varargs1(Object s = ", ", Object... xs = ", ")"]);
    def!(varargs "varargs2", [arr(PrimInt)], &["varargs2(int... xs = ", ")"]);
    def!(varargs "varargs2", [arr(PrimDouble)], &["varargs2(double... xs = ", ")"]);
    def!(varargs "varargs3", [arr(s())], &["varargs3(String... xs = ", ")"]);
    def!(varargs "varargs3", [arr(Comparable)], &["varargs3(Comparable... xs = ", ")"]);
    def!(varargs "varargs3", [arr(Object)], &["varargs3(Object... xs = ", ")"]);
    def!(varargs "varargs4", [arr(Integer)], &["varargs4(Integer... xs = ", ")"]);
    def!(varargs "varargs4", [arr(PrimInt)], &["varargs4(int... xs = ", ")"]);
    def!(varargs "varargs5", [arr(PrimInt)], &["varargs5(int... xs = ", ")"]);
    def!(varargs "varargs5", [PrimInt, arr(PrimInt)], &["varargs5(int a1 = ", ", int... xs = ", ")"]);
    def!(varargs "varargs5", [PrimInt, PrimInt, arr(PrimInt)], &[
        "varargs5(int a1 = ",
        ", int a2 = ",
        ", int... xs = ",
        ")"
    ]);
    def!(varargs "varargs5", [PrimInt, PrimInt, PrimInt, arr(PrimInt)], &[
        "varargs5(int a1 = ",
        ", int a2 = ",
        ", int a3 = ",
        ", int... xs = ",
        ")"
    ]);
    def!(varargs "varargs6", [s(), arr(PrimInt)], &["varargs6(String a1 = ", ", int... xs = ", ")"]);
    def!(varargs "varargs6", [Object, PrimInt, arr(PrimInt)], &[
        "varargs6(Object a1 = ",
        ", int a2 = ",
        ", int... xs = ",
        ")"
    ]);
    def!(varargs "varargs7", [arr(PrimInt)], &["varargs7(int... xs = ", ")"]);
    def!(varargs "varargs7", [PrimShort, arr(PrimInt)], &["varargs7(short a1 = ", ", int... xs = ", ")"]);
    def!("mNullAmbiguous", [s()], &["mNullAmbiguous(String s = ", ")"]);
    def!("mNullAmbiguous", [PrimInt], &["mNullAmbiguous(int i = ", ")"]);
    def!("mNullAmbiguous", [File], &["mNullAmbiguous(File f = ", ")"]);
    def!("mNullAmbiguous2", [s()], &["mNullNonAmbiguous(String s = ", ")"]);
    def!("mNullAmbiguous2", [File], &["mNullAmbiguous(File f = ", ")"]);
    def!("mNullAmbiguous2", [Object], &["mNullAmbiguous(Object o = ", ")"]);
    def!("mNullNonAmbiguous", [s()], &["mNullNonAmbiguous(String s = ", ")"]);
    def!("mNullNonAmbiguous", [PrimInt], &["mNullNonAmbiguous(int i = ", ")"]);
    def!(varargs "mVarargsIgnoredTail", [PrimInt, arr(PrimDouble)], &[
        "mVarargsIgnoredTail(int i = ",
        ", double... ds = ",
        ")"
    ]);
    def!(varargs "mVarargsIgnoredTail", [arr(PrimInt)], &["mVarargsIgnoredTail(int... is = ", ")"]);
    def!("mLowRankWins", [PrimInt, PrimInt, Object], &["mLowRankWins(int x = ", ", int y = ", ", Object o = ", ")"]);
    def!(
        "mLowRankWins",
        [Integer, Integer, s()],
        &["mLowRankWins(Integer x = ", ", Integer y = ", ", String s = ", ")"]
    );
    def!(
        "mRareWrappings",
        [File, PrimDouble, Double, PrimDouble, PrimBoolean],
        &["mRareWrappings(File f = ", ", double d1 = ", ", Double d2 = ", ", double d3 = ", ", b = ", ")"]
    );
    def!(
        "mRareWrappings",
        [Object, PrimDouble, Double, Double, PrimBoolean],
        &["mRareWrappings(Object o = ", ", double d1 = ", ", Double d2 = ", ", double d3 = ", ", b = ", ")"]
    );
    def!(
        "mRareWrappings",
        [s(), PrimDouble, Double, Double, PrimBoolean],
        &["mRareWrappings(String s = ", ", double d1 = ", ", Double d2 = ", ", double d3 = ", ", b = ", ")"]
    );
    def!("mRareWrappings2", [s()], &["mRareWrappings2(String s = ", ")"]);
    def!("mRareWrappings2", [PrimByte], &["mRareWrappings2(byte b = ", ")"]);
    b = b.getter("getFile", File, || Ok(JavaValue::Bean(Rc::new(Bean::new("java.io.File", "file")))));
    def!("mSeqToArrayNonOverloaded", [arr(s()), s()], &["mSeqToArrayNonOverloaded(String[] ", ", String ", ")"]);
    def!("mSeqToArrayGoodHint", [arr(s()), s()], &["mSeqToArrayGoodHint(String[] ", ", String ", ")"]);
    def!("mSeqToArrayGoodHint", [arr(s()), PrimInt], &["mSeqToArrayGoodHint(String[] ", ", int ", ")"]);
    def!("mSeqToArrayGoodHint2", [arr(s()), s()], &["mSeqToArrayGoodHint2(String[] ", ", String ", ")"]);
    def!("mSeqToArrayGoodHint2", [s()], &["mSeqToArrayGoodHint2(String ", ")"]);
    def!("mSeqToArrayPoorHint", [arr(s()), s()], &["mSeqToArrayPoorHint(String[] ", ", String ", ")"]);
    def!("mSeqToArrayPoorHint", [s(), PrimInt], &["mSeqToArrayPoorHint(String ", ", int ", ")"]);
    def!("mSeqToArrayPoorHint2", [arr(s())], &["mSeqToArrayPoorHint2(String[] ", ")"]);
    def!("mSeqToArrayPoorHint2", [s()], &["mSeqToArrayPoorHint2(String ", ")"]);
    def!("mSeqToArrayPoorHint3", [arr(s())], &["mSeqToArrayPoorHint3(String[] ", ")"]);
    def!("mSeqToArrayPoorHint3", [arr(PrimInt)], &["mSeqToArrayPoorHint3(int[] ", ")"]);
    def!("mStringArrayVsListPreference", [arr(s())], &["mStringArrayVsListPreference(String[] ", ")"]);
    def!("mStringArrayVsListPreference", [List], &["mStringArrayVsListPreference(List ", ")"]);
    def!("mStringArrayVsObjectArrayPreference", [arr(s())], &["mStringArrayVsObjectArrayPreference(String[] ", ")"]);
    def!("mStringArrayVsObjectArrayPreference", [arr(Object)], &["mStringArrayVsObjectArrayPreference(Object[] ", ")"]);
    def!("mIntArrayVsIntegerArrayPreference", [arr(PrimInt)], &["mIntArrayVsIntegerArrayPreference(int[] ", ")"]);
    def!("mIntArrayVsIntegerArrayPreference", [arr(Integer)], &["mIntArrayVsIntegerArrayPreference(Integer[] ", ")"]);
    def!("mIntArrayNonOverloaded", [arr(PrimInt)], &["mIntArrayNonOverloaded(int[] ", ")"]);
    def!("mIntegerArrayNonOverloaded", [arr(Integer)], &["mIntegerArrayNonOverloaded(Integer[] ", ")"]);
    def!("mIntegerListNonOverloaded", [List], &["mIntegerListNonOverloaded(List<Integer> ", ")"]);
    def!("mStringListNonOverloaded", [List], &["mStringListNonOverloaded(List<String> ", ")"]);
    def!("mStringArrayNonOverloaded", [arr(s())], &["mStringArrayNonOverloaded(String[] ", ")"]);
    def!("mObjectListNonOverloaded", [List], &["mObjectListNonOverloaded(List<Object> ", ")"]);
    def!("mObjectArrayNonOverloaded", [arr(Object)], &["mObjectArrayNonOverloaded(Object[] ", ")"]);
    def!("mIntegerArrayOverloaded", [arr(Integer), PrimInt], &["mIntegerArrayOverloaded(Integer[] ", ", int ", ")"]);
    def!("mIntegerArrayOverloaded", [Object, PrimBoolean], &["mIntegerArrayOverloaded(Object ", ", boolean ", ")"]);
    def!("mStringArrayOverloaded", [arr(s()), PrimInt], &["mStringArrayOverloaded(String[] ", ", int ", ")"]);
    def!("mStringArrayOverloaded", [Object, PrimBoolean], &["mStringArrayOverloaded(Object ", ", boolean ", ")"]);
    def!("mCharArrayOverloaded", [arr(PrimChar), PrimInt], &["mCharArrayOverloaded(char[] ", ", int ", ")"]);
    def!("mCharArrayOverloaded", [arr(Character), s()], &["mCharArrayOverloaded(Character[] ", ", String ", ")"]);
    def!("mCharArrayOverloaded", [Object, PrimBoolean], &["mCharArrayOverloaded(Object ", ", boolean ", ")"]);
    def!(
        "mStringArrayArrayOverloaded",
        [arr(arr(s())), PrimInt],
        &["mStringArrayArrayOverloaded(String[][] ", ", int ", ")"]
    );
    def!(
        "mStringArrayArrayOverloaded",
        [Object, PrimBoolean],
        &["mStringArrayArrayOverloaded(Object ", ", boolean ", ")"]
    );
    def!("mIntArrayArrayOverloaded", [arr(arr(PrimInt))], &["mIntArrayArrayOverloaded(", ")"]);
    def!("mIntArrayArrayOverloaded", [s()], &["mIntArrayArrayOverloaded(", ")"]);
    def!("mArrayOfListsOverloaded", [arr(List)], &["mArrayOfListsOverloaded(", ")"]);
    def!("mArrayOfListsOverloaded", [s()], &["mArrayOfListsOverloaded(", ")"]);
    def!("mIntArrayArrayNonOverloaded", [arr(arr(PrimInt))], &["mIntArrayArrayNonOverloaded(", ")"]);
    def!("mArrayOfListsNonOverloaded", [arr(List)], &["mArrayOfListsNonOverloaded(", ")"]);
    def!(varargs "mStringArrayVarargsNonOverloaded", [arr(s())], &["mStringArrayVarargsNonOverloaded(String[] ", ")"]);
    def!(varargs "mStringArrayVarargsOverloaded", [arr(s())], &["mStringArrayVarargsNonOverloaded(String[] ", ")"]);
    def!(varargs "mStringArrayVarargsOverloaded1", [arr(s())], &["mStringArrayVarargsOverloaded1(String[] ", ")"]);
    def!("mStringArrayVarargsOverloaded1", [List], &["mStringArrayVarargsOverloaded1(List ", ")"]);
    def!(varargs "mStringArrayVarargsOverloaded2", [arr(s())], &["mStringArrayVarargsOverloaded2(String[] ", ")"]);
    def!("mStringArrayVarargsOverloaded2", [s()], &["mStringArrayVarargsOverloaded2(String ", ")"]);
    def!(varargs "mStringArrayVarargsOverloaded3", [arr(s())], &["mStringArrayVarargsOverloaded3(String[] ", ")"]);
    def!("mStringArrayVarargsOverloaded3", [s(), s()], &["mStringArrayVarargsOverloaded3(String ", ", String ", ")"]);
    def!(varargs "mStringArrayVarargsOverloaded4", [arr(s())], &["mStringArrayVarargsOverloaded4(String[] ", ")"]);
    def!(varargs "mStringArrayVarargsOverloaded4", [arr(List)], &["mStringArrayVarargsOverloaded4(List[] ", ")"]);
    def!("mListOrString", [List], &["mListOrString(List ", ")"]);
    def!("mListOrString", [s()], &["mListOrString(String ", ")"]);
    def!("mListListOrString", [List], &["mListListOrString(List ", ")"]);
    def!("mListListOrString", [s()], &["mListListOrString(String ", ")"]);
    def!("mMapOrBoolean", [Map], &["mMapOrBoolean(Map ", ")"]);
    def!("mMapOrBoolean", [PrimBoolean], &["mMapOrBoolean(boolean ", ")"]);
    def!(varargs "mMapOrBooleanVarargs", [arr(Map)], &["mMapOrBooleanVarargs(Map... ", ")"]);
    def!(varargs "mMapOrBooleanVarargs", [arr(PrimBoolean)], &["mMapOrBooleanVarargs(boolean... ", ")"]);
    def!("mMapOrBooleanFixedAndVarargs", [Map], &["mMapOrBooleanFixedAndVarargs(Map ", ")"]);
    def!("mMapOrBooleanFixedAndVarargs", [PrimBoolean], &["mMapOrBooleanFixedAndVarargs(boolean ", ")"]);
    def!(varargs "mMapOrBooleanFixedAndVarargs", [arr(Map)], &["mMapOrBooleanFixedAndVarargs(Map... ", ")"]);
    def!(varargs "mMapOrBooleanFixedAndVarargs", [arr(PrimBoolean)], &[
        "mMapOrBooleanFixedAndVarargs(boolean... ",
        ")"
    ]);
    def!("mNumberOrArray", [Number], &["mNumberOrArray(Number ", ")"]);
    def!("mNumberOrArray", [arr(Object)], &["mNumberOrArray(Object[] ", ")"]);
    def!("mIntOrArray", [PrimInt], &["mIntOrArray(int ", ")"]);
    def!("mIntOrArray", [arr(Object)], &["mIntOrArray(Object[] ", ")"]);
    b = m(
        b,
        "mDateOrArray",
        &[Date],
        false,
        Box::new(|a| match &a[0] {
            JavaValue::Date(millis, _) => Ok(string(format!("mDateOrArray(Date {millis})"))),
            _ => Err(ModelError::unchecked("java.lang.NullPointerException", "")),
        }),
    );
    def!("mDateOrArray", [arr(Object)], &["mDateOrArray(Object[] ", ")"]);
    def!("mStringOrArray", [s()], &["mStringOrArray(String ", ")"]);
    def!("mStringOrArray", [arr(Object)], &["mStringOrArray(Object[] ", ")"]);
    def!("mBooleanOrArray", [PrimBoolean], &["mBooleanOrArray(boolean ", ")"]);
    def!("mBooleanOrArray", [arr(Object)], &["mBooleanOrArray(Object[] ", ")"]);
    def!("mMapOrArray", [Map], &["mMapOrArray(Map ", ")"]);
    def!("mMapOrArray", [arr(Object)], &["mMapOrArray(Object[] ", ")"]);
    def!("mListOrArray", [List], &["mListOrArray(List ", ")"]);
    def!("mListOrArray", [arr(Object)], &["mListOrArray(Object[] ", ")"]);
    def!("mSetOrArray", [Set], &["mSetOrArray(Set ", ")"]);
    def!("mSetOrArray", [arr(Object)], &["mSetOrArray(Object[] ", ")"]);
    def!("mCharNonOverloaded", [PrimChar], &["mCharNonOverloaded(char ", ")"]);
    def!("mCharacterNonOverloaded", [Character], &["mCharacterNonOverloaded(Character ", ")"]);
    def!("mCharOrCharacterOverloaded", [PrimChar], &["mCharOrCharacterOverloaded(char ", ")"]);
    def!("mCharOrCharacterOverloaded", [Character], &["mCharOrCharacterOverloaded(Character ", ")"]);
    def!("mCharOrBooleanOverloaded", [PrimChar], &["mCharOrBooleanOverloaded(char ", ")"]);
    def!("mCharOrBooleanOverloaded", [PrimBoolean], &["mCharOrBooleanOverloaded(boolean ", ")"]);
    def!("mCharOrStringOverloaded", [PrimChar, PrimBoolean], &["mCharOrStringOverloaded(char ", ", boolean ", ")"]);
    def!("mCharOrStringOverloaded", [s(), PrimInt], &["mCharOrStringOverloaded(String ", ", int ", ")"]);
    def!(
        "mCharacterOrStringOverloaded",
        [Character, PrimBoolean],
        &["mCharacterOrStringOverloaded(Character ", ", boolean ", ")"]
    );
    def!("mCharacterOrStringOverloaded", [s(), PrimInt], &["mCharacterOrStringOverloaded(String ", ", int ", ")"]);
    def!("mCharOrStringOverloaded2", [s()], &["mCharOrStringOverloaded2(String ", ")"]);
    def!("mCharOrStringOverloaded2", [PrimChar], &["mCharOrStringOverloaded2(char ", ")"]);
    def!("mCharacterOrStringOverloaded2", [s()], &["mCharacterOrStringOverloaded2(String ", ")"]);
    def!("mCharacterOrStringOverloaded2", [Character], &["mCharacterOrStringOverloaded2(Character ", ")"]);

    let list = |items: Vec<JavaValue>| JavaValue::List(items);
    b = b.getter("getJavaString", s(), || Ok(string("s")));
    b = b.getter("getJavaStringList", List, move || Ok(list(strings(&["a", "b"]))));
    b = b.getter("getJavaString2List", List, move || Ok(list(strings(&["aa", "bb"]))));
    b = b.getter("getJavaStringListList", List, move || {
        Ok(list(vec![list(strings(&["a", "b"])), list(strings(&["c"]))]))
    });
    // ObjectWrapper.wrap of each inner list, with the environment's wrapper (DefaultObjectWrapper).
    b = b.getter("getJavaStringSequenceList", List, move || {
        let wrapped = |items: &[&str]| -> ModelResult<JavaValue> {
            Ok(JavaValue::Model(beans::wrap(list(strings(items)))?.expect("not null")))
        };
        Ok(list(vec![wrapped(&["a", "b"])?, wrapped(&["c"])?]))
    });
    b = b.getter("getJavaListOfIntArrays", List, move || {
        Ok(list(vec![
            JavaValue::Array(PrimInt, ints(&[1, 2, 3])),
            JavaValue::Array(PrimInt, vec![]),
            JavaValue::Array(PrimInt, ints(&[4])),
        ]))
    });
    b = b.getter("getJavaIntegerListList", List, move || Ok(list(vec![list(ints(&[1, 2])), list(ints(&[3]))])));
    b = b.getter("getJavaIntegerList", List, move || Ok(list(ints(&[1, 2]))));
    b = b.getter("getJavaByteList", List, move || {
        Ok(list(vec![JavaValue::Number(N::Byte(1)), JavaValue::Number(N::Byte(2))]))
    });
    b = b.getter("getJavaCharacterList", List, move || {
        Ok(list(vec![JavaValue::Char('c' as u16), JavaValue::Char('C' as u16)]))
    });
    b = b.getter("getJavaStringArray", arr(s()), || Ok(JavaValue::Array(JClass::String, strings(&["a", "b"]))));
    b = b.getter("getJavaIntArray", arr(PrimInt), || Ok(JavaValue::Array(PrimInt, ints(&[11, 22]))));
    b = b.getter("getJavaIntegerArray", arr(Integer), || Ok(JavaValue::Array(Integer, ints(&[11, 22]))));
    b = b.getter("getJavaEmptyStringArray", arr(s()), || Ok(JavaValue::Array(JClass::String, vec![])));
    b = b.getter("getJavaStringArrayArray", arr(arr(s())), || {
        Ok(JavaValue::Array(
            arr(JClass::String),
            vec![
                JavaValue::Array(JClass::String, strings(&["a", "b"])),
                JavaValue::Array(JClass::String, vec![]),
                JavaValue::Array(JClass::String, strings(&["c"])),
            ],
        ))
    });
    b = b.getter("getJavaObjectArray", arr(Object), || Ok(JavaValue::Array(Object, strings(&["a", "b"]))));
    let model = |m: Model| -> ModelResult<JavaValue> { Ok(JavaValue::Model(m)) };
    b = b.getter("getHashAndScalarModel", TemplateModel, move || model(Rc::new(HashAndScalarModel)));
    b = b.getter("getBooleanAndScalarModel", TemplateModel, move || model(Rc::new(BooleanAndScalarModel)));
    b = b.getter("getAllModels", TemplateModel, move || model(Rc::new(AllTemplateModels)));
    let number_model = || host("freemarker.template.TemplateNumberModel");
    let boolean_model = || host("freemarker.template.TemplateBooleanModel");
    b = b.getter("getAdaptedNumber", number_model(), move || model(Rc::new(MyAdapterNumberModel)));
    b = b.getter("getWrapperNumber", number_model(), move || model(Rc::new(MyWrapperNumberModel)));
    b = b.getter("getStringAdaptedToBoolean", boolean_model(), move || {
        model(Rc::new(AdaptedBoolean { value: false, only_string: false }))
    });
    b = b.getter("getStringAdaptedToBoolean2", boolean_model(), move || {
        model(Rc::new(AdaptedBoolean { value: true, only_string: true }))
    });
    b = b.getter("getStringWrappedAsBoolean", boolean_model(), move || {
        model(Rc::new(WrapperBoolean { value: true, wrapped: string("yes") }))
    });
    b = b.getter("getBooleanWrappedAsAnotherBoolean", boolean_model(), move || {
        model(Rc::new(WrapperBoolean { value: false, wrapped: JavaValue::Boolean(true) }))
    });
    def!(
        "bugReport363",
        [Map, List],
        &["Executed: testMethod(Map fields, List listField) on input: fields=", " and listField=", ""]
    );
    def!(varargs "bugReport363", [arr(Object)], &["Executed: testMethod(Object... fields) on input: fields=", ""]);

    // AlphabeticalMethodSorter sorts the method descriptors; ClassIntrospector then adds them walking the sorted list
    // backwards (ClassIntrospector.java:346-349), so the overloads of a name are added in the reverse order.
    b.sort_methods(|x: &JavaMethod, y: &JavaMethod| {
        let res = x.to_java_string().cmp(&y.to_java_string());
        if desc { res } else { res.reverse() }
    })
    .model()
}

/// `NumberAndStringModel`: a string that is also a number, its length.
pub struct NumberAndStringModel(Option<String>);
impl TemplateModel for NumberAndStringModel {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.NumberAndStringModel"
    }
    fn as_number(&self) -> Option<&dyn NumberModel> {
        Some(self)
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl NumberModel for NumberAndStringModel {
    fn get_as_number(&self) -> ModelResult<Number> {
        match &self.0 {
            Some(s) => Ok(Number::Int(s.encode_utf16().count() as i32)),
            None => Err(ModelError::unchecked("java.lang.NullPointerException", "")),
        }
    }
}
impl ScalarModel for NumberAndStringModel {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(self.0.clone())
    }
}

/// `HashAndScalarModel`: an empty extended hash (that answers any key) that is also a string.
pub struct HashAndScalarModel;
impl TemplateModel for HashAndScalarModel {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.HashAndScalarModel"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl HashModel for HashAndScalarModel {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(Some(SimpleScalar::model(format!("mapValue for {key}"))))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(true)
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        Some(Ok(Vec::new()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(Ok(Vec::new()))
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(0))
    }
}
impl ScalarModel for HashAndScalarModel {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some("scalarValue".into()))
    }
}

/// `BooleanAndScalarModel`: `true` that is also the string `"s"`.
pub struct BooleanAndScalarModel;
impl TemplateModel for BooleanAndScalarModel {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.BooleanAndScalarModel"
    }
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        Some(self)
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl BooleanModel for BooleanAndScalarModel {
    fn get_as_boolean(&self) -> ModelResult<bool> {
        Ok(true)
    }
}
impl ScalarModel for BooleanAndScalarModel {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some("s".into()))
    }
}

/// `AllTemplateModels`: a string, number, date-time, boolean, empty extended hash, empty sequence and empty
/// collection at once.
pub struct AllTemplateModels;
impl TemplateModel for AllTemplateModels {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.AllTemplateModels"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_number(&self) -> Option<&dyn NumberModel> {
        Some(self)
    }
    fn as_date(&self) -> Option<&dyn DateModel> {
        Some(self)
    }
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}
impl ScalarModel for AllTemplateModels {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some("s".into()))
    }
}
impl NumberModel for AllTemplateModels {
    fn get_as_number(&self) -> ModelResult<Number> {
        Ok(Number::Int(1))
    }
}
impl DateModel for AllTemplateModels {
    fn get_as_millis(&self) -> ModelResult<i64> {
        Ok(0)
    }
    fn date_type(&self) -> DateType {
        DateType::DateTime
    }
}
impl BooleanModel for AllTemplateModels {
    fn get_as_boolean(&self) -> ModelResult<bool> {
        Ok(true)
    }
}
impl HashModel for AllTemplateModels {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(Some(SimpleScalar::model(format!("value for key {key}"))))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(true)
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        Some(Ok(Vec::new()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(Ok(Vec::new()))
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(0))
    }
}
impl SequenceModel for AllTemplateModels {
    fn get(&self, _index: usize) -> ModelResult<Option<Model>> {
        Ok(None)
    }
    fn size(&self) -> ModelResult<usize> {
        Ok(0)
    }
}
impl CollectionModel for AllTemplateModels {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        Ok(Vec::new())
    }
}

/// `OverloadedMethods2.MyAdapterNumberModel`: the number 122, adapted to `double` as 123.0001, to `Double` as
/// 123.0002, to anything else as the `Long` 124.
pub struct MyAdapterNumberModel;
impl TemplateModel for MyAdapterNumberModel {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.OverloadedMethods2$MyAdapterNumberModel"
    }
    fn as_number(&self) -> Option<&dyn NumberModel> {
        Some(self)
    }
    fn adapted_object(&self, hint: &JClass) -> Option<JavaValue> {
        Some(JavaValue::Number(match hint {
            JClass::PrimDouble => Number::Double(123.0001),
            JClass::Double => Number::Double(123.0002),
            _ => Number::Long(124),
        }))
    }
}
impl NumberModel for MyAdapterNumberModel {
    fn get_as_number(&self) -> ModelResult<Number> {
        Ok(Number::Int(122))
    }
}

/// `OverloadedMethods2.MyWrapperNumberModel`: the number 122 wrapping the `Double` 123.0001.
pub struct MyWrapperNumberModel;
impl TemplateModel for MyWrapperNumberModel {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.OverloadedMethods2$MyWrapperNumberModel"
    }
    fn as_number(&self) -> Option<&dyn NumberModel> {
        Some(self)
    }
    fn wrapped_object(&self) -> Option<JavaValue> {
        Some(JavaValue::Number(Number::Double(123.0001)))
    }
}
impl NumberModel for MyWrapperNumberModel {
    fn get_as_number(&self) -> ModelResult<Number> {
        Ok(Number::Int(122))
    }
}

/// `MyStringWrapperAsBooleanModel` (`true` wrapping `"yes"`) and `MyBooleanWrapperAsAnotherBooleanModel` (`false`
/// wrapping `Boolean.TRUE`): a boolean that is a `WrapperTemplateModel`.
pub struct WrapperBoolean {
    value: bool,
    wrapped: JavaValue,
}
impl TemplateModel for WrapperBoolean {
    fn class_name(&self) -> &str {
        if self.value {
            "freemarker.test.templatesuite.models.OverloadedMethods2$MyStringWrapperAsBooleanModel"
        } else {
            "freemarker.test.templatesuite.models.OverloadedMethods2$MyBooleanWrapperAsAnotherBooleanModel"
        }
    }
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        Some(self)
    }
    fn wrapped_object(&self) -> Option<JavaValue> {
        Some(self.wrapped.clone())
    }
}
impl BooleanModel for WrapperBoolean {
    fn get_as_boolean(&self) -> ModelResult<bool> {
        Ok(self.value)
    }
}

/// `MyStringAdaptedToBooleanModel` (`false`, adapted to `"yes"`, or to `Boolean.TRUE` for a `Boolean`/`boolean`
/// hint) and `MyStringAdaptedToBooleanModel2` (`true`, always adapted to `"yes"`): a boolean that is an
/// `AdapterTemplateModel`.
pub struct AdaptedBoolean {
    value: bool,
    only_string: bool,
}
impl TemplateModel for AdaptedBoolean {
    fn class_name(&self) -> &str {
        if self.only_string {
            "freemarker.test.templatesuite.models.OverloadedMethods2$MyStringAdaptedToBooleanModel2"
        } else {
            "freemarker.test.templatesuite.models.OverloadedMethods2$MyStringAdaptedToBooleanModel"
        }
    }
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        Some(self)
    }
    fn adapted_object(&self, hint: &JClass) -> Option<JavaValue> {
        Some(if self.only_string || !matches!(hint, JClass::Boolean | JClass::PrimBoolean) {
            string("yes")
        } else {
            JavaValue::Boolean(true)
        })
    }
}
impl BooleanModel for AdaptedBoolean {
    fn get_as_boolean(&self) -> ModelResult<bool> {
        Ok(self.value)
    }
}
