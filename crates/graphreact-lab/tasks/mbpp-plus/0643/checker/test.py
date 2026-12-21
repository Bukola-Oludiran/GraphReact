class np:
    """What these tests use of numpy, where there is no numpy.

    The tests ask whether a value is an array, and whether two values
    are close. With no numpy no value is an array. Two numbers are close
    as numpy has it: when they are equal, or when neither is infinite
    and `|out - exp| <= atol + rtol * |exp|`. Two lists or tuples are
    close when they are as long as each other and close item by item.
    Nothing else is close. Where numpy would stretch one number over a
    list, or refuse a list whose rows differ in length, this does not.
    """

    ndarray = ()
    float64 = float32 = None

    @staticmethod
    def allclose(out, exp, rtol=1e-05, atol=1e-08):
        rows = (list, tuple)
        if isinstance(out, rows) and isinstance(exp, rows):
            return len(out) == len(exp) and all(
                np.allclose(one, other, rtol, atol) for one, other in zip(out, exp)
            )
        numbers = (bool, int, float, complex)
        if not (isinstance(out, numbers) and isinstance(exp, numbers)):
            return False
        if out == exp:
            return True
        infinite = float("inf")
        try:
            if abs(out) == infinite or abs(exp) == infinite:
                return False
            return abs(out - exp) <= atol + rtol * abs(exp)
        except OverflowError:
            return False
from math import inf

def is_floats(x) -> bool:
    # check if it is float; List[float]; Tuple[float]
    if isinstance(x, float):
        return True
    if isinstance(x, (list, tuple)):
        return all(isinstance(i, float) for i in x)
    if isinstance(x, np.ndarray):
        return x.dtype == np.float64 or x.dtype == np.float32
    return False


def assertion(out, exp, atol):
    if atol == 0 and is_floats(exp):
        atol = 1e-6
    if out != exp and atol != 0:
        assert np.allclose(out, exp, rtol=1e-07, atol=atol)
    else:
        assert out == exp, f"out: {out}, exp: {exp}"


inputs = [['pythonzabc.'], ['zxyabc.'], ['  lang  .'], ['zzzxyabczzz'], ['zzzxyabczzz xxzzxxyz zzzz abczyz baaz azzbzz'], [''], ['baaz'], ['zzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzz'], ['zzzz'], ['zzzzzzzxyabczzz'], ['zzzzbaaz'], ['xxzzxxyz'], ['zzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyyz baaz azzbzz'], ['zzzzzzzxyabczzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzz'], ['azzbzzz'], ['baabaazz'], ['yabczyyz'], ['gfzzzzzzzxyabczzzzzxyabczzz'], ['zzzzzabczyz'], ['yz'], ['baabazazz'], ['zzzzzzzxyabczzzzzxyabczzz xxzzxxyz zzzzzxyabczyz baaz azzbzzz'], ['zzzzxzzxyabczyz'], ['zzzxyabczzz xxzzxxyz zzzzczxyabczzzzz abczyz baaz azzbzz'], ['zzzxyabczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzz'], ['zzzxyabczzz xxzzxxyz zzzzzxyabzzzzzzzxzyabczzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzzczzzzz abczyz baaz azzbzz'], ['azazzbzzzczzzzzzbzzz'], ['azabzzz'], ['abczyyz'], ['yabczyyzzzxyabczzzz'], ['zzzzzzzxyabczyyzzzxyabczzzzyabczzz'], ['zzzzzzzzzzzzxyabzzzzzzzxzyabczzzzzxyabczzzxyabczyyzzzxyabczzzzyabczzz'], ['xxzzxxyzzzzzzxyabczzzzz'], ['yabczyyzzzxyxabczzzz'], ['yabczyyzzxxzzxxyzzxyabczzzz'], ['gfzzzzzzz'], ['yabczyyabczzzz'], ['yabczzxxyzzxyabczz'], ['zzzxyabczzz xxzzxxyz zzzzczxyabczzzzzzzxyabczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzz'], ['zzzzazzbzzzczzzzz'], ['azbczyyz'], ['zzzzzzz'], ['zzzzzzzzzzzzxyabzzzzzzzxzyabczzzzzxyabczzzxyzabczyyzzzxyabczzzzyabczzz'], ['zzzxyabczzz xxzzxxyz zzzzczxyabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzz'], ['azzbzzzzzxyabczzz xxzzxxyz zzzzzxyabzzzzzzzxzyabczzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzzczzzzz abczyz baaz azzbzzz'], ['yabczzzzczxyabczzzzzzzxyabczzzzyyzzxxzzxxyzzxyabczzzz'], ['zzzxyabczzz xxzzxxyz zzzzczxyabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzzzzzzzxyabzzzzzzzxzyabczzzzzxyabczzz abczyz baaz azzbzz'], ['azzbzzzzzzzzxyabzzzzzzzxzyabczzzzzxyabczzz'], ['zzzxyabczzz xxzzxxyz zzzz xxzzxxyzzzzzzxyabczzzzzabczyz baaz azzbzz'], ['zzzz zzzxyabczzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzz'], ['yzz'], ['zzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyyz baaxz azzbzz'], ['azzbzzzzzxyabczzz xxzzxxyz zzzzzxyabzzzzzzzxzyabczzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzzczzzzz abczyz baaz azzbzzzaabaazz'], ['zzzz zzzxyabczzzzzxyabczzabczzzzz abczyz baaz azzbzzz'], ['zzzxyabczzz xxzzxxyz zzzzczxyzzzxyabczzz xxzzxxyz zzzzczxyabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzzabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zyzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzz'], ['azzbzzzzzxyabczzz xxzzxxyz zzzzzxyabzazzzzzzxzyabczzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzzczzzzz abczyz baaz azzbzzzaabaazz'], ['yabczyyzzzxybxabczzzz'], ['zzzxyabczzz xxzzxxyz zzzzczxyabczzzzzzzxyabxczzz xxzzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzzzzzzzxyabzzzzzzzxzyabczzzzzxyabczzz abczyz baaz azzbzz'], ['zzzzazzbzzzczzzzzzzzz'], ['yabczzxxyzzxy'], ['azbczzzzxzzxyabczyzyz'], ['zzzzazzbzbaazzzczzzzz'], ['zzzxyabczzz xxzzxxyz zzzzczxyabczzzzzzzxyabxczzz xxzzxxyzzzzzzxzyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzz'], ['zzzxyabczzz xxzzxxyz zzzzczxyazzbzzzzzxyabczzzabczzzzz abczyz baaz azzbzz'], ['azazzbzzzczzzzzzbzzzzzzczxyabczzzzzzzxyabxczzz'], ['zzzzz zzzxyabczzzxyabczzzzzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzz'], ['zzzz zzzxyabczzzzzxyabczzz xxzzxxyz zzzzzxyabczzzaaz azzbzzz'], ['zzzzzzzzzzzxyabczzzzzxyabczzz zzzxyabczzzzzxyazabzzzabczzz xxzzxxyz zzzzzxyabczzzaaz azzbzzz'], ['azazzbzzzczzzzazzbzzzzzzczxyazzzzzzzxyabczzzzzzzxyabxczzz'], ['gfzzzzzzzzxyabczzz xxzzxxyz zzzzczxyzzzxyabczzz xxzzxxyz zzzzczxyabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzzabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zyzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzzzz'], ['yabczyyabczzzzxxzzxxyz'], ['yabczzzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzzczxyabczzzzzzzxyabczzzzyyzzxxzzxxyzzxyabczzzz'], ['zzzzzzxyabczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzz'], ['yabczzxxxyzzxy'], ['zzzzzzzz'], ['zzzxyazzzzzzzzbczzz'], ['zzzzzxyabczzzzz'], ['zzzxyabczzz xxzzxxzzzxyabczzz xxzzxxyz zzzzczxyzzzxyabczzz xxzzxxyz zzzzczxyabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzzabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zyzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzzxyabczzzzz abczyyz baaxz azzbzz'], ['zzzxyabczzz xxzzxxyz zzzzczzzzzczxyabczzzzzzzxyabczzzxyabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzzzzzzzxyabzzzzzzzxzyabczzzzzxyabczzz abczyz baaz azzbzz'], ['azazzbzzzczzzzazzbzzzzzzzzzzzxyabczzzzzxyabczzz zzzxyabczzzzzxyazabzzzabczzz xxzzxxyz zzzzzxyabczzzaaz azzbzzzzzzzzzczxyazzzzzzzxyabczzzzzzzxyabxzzz'], ['zzzzz zzzxyabczzzxyabczzzzzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzzz'], ['azzbzzzzzzzzxyabzzzzzzzxzyabczzzzzxyabczyzzzxyabczzzyzzxxzzxxyzzxyabczzzzyabczzz'], ['yabczzzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzzczxyabczzzzzzzxyayabczyyzxyzzxyabczzzz'], ['zzzzzzzzzzzzzxyabczzzzz'], ['yyzzz'], ['xxzzzxzxyz'], ['zzzzazzbzzzczzzzzzzz'], ['zzzzazzbzzzxyabczzz xxzzxxyz zzzzczxyabczzzzzzzxyabxczzz xxzzxxyzzzzzzxyabczzzzz zzzzczxyabczzzzz abczyz baaz azzbzzz abczyz baaz azzbzzzzzczzzzzzzzz'], ['azzbzzzzzxyabczzz xxzzxxyz zzzzzxyabzzzzzzzxzyabczzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzzbzzzczzzzz abczyz baaz azzbzzzaabaazz'], ['zzzzzxyabczzzaaz'], ['zzzzazzbzzzxyabczzz'], ['yyzzzzzzazzbzzzczzzzzz'], ['gfzzzzczxyzzzxyabczzzzzzzzzz'], ['azzzzzz zzzxyabczzzxyabczzzzzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzzz'], ['azazzbzzzczzzzazzbzzzzzzzczxyazzzzzzzxyabczzzzzzzxyabxczzz'], ['yyzzzzzzzzabczyz'], ['zzzzzz'], ['yyyzzz'], ['zzzzzxyabczyz'], ['zzzzz'], ['azzbzzzaabaazz'], ['azazzbzzzczzzzazzbzzzzzzzzzzzxyabczzzzzxyabczzz'], ['yabczzzzz zzzxyabczzzxyabczzzzzzzzxyabczzz xxzzxxyz zzzzzxyabczzzzz abczyz baaz azzbzzzxy'], ['zzzzzzzzzzxyabczzzaaz'], ['yabyabczyyzzzxyxabczzzzczyyzzzxybxabczzzz'], ['zzzzzxzzxyabczyz']]
results = [True, False, False, True, True, False, False, True, True, True, True, True, True, True, True, True, True, True, True, False, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True, True]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(text_match_wordz_middle(*inp), exp, 0)
