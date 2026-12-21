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


inputs = [[['red', 'black', 'white', 'green', 'orange'], 'ack'], [['red', 'black', 'white', 'green', 'orange'], 'abc'], [['red', 'black', 'white', 'green', 'orange'], 'ange'], [[], 'abc'], [[], ''], [[], 'abac'], [[], 'aabac'], [['aabac', '', 'aabac', 'mHUIYqZU'], 'aabac'], [[], 'acbc'], [[], 'aabaac'], [[], 'acbacbcc'], [['aabac', '', 'aabac'], 'aabac'], [['acbc', 'acbacbcc'], 'acbacbcc'], [['acbc', 'acbacbcc'], 'acbacbccacbacbcc'], [['acabcbc', 'acbacbcc'], 'acbacbccacbacbcc'], [['mHUIYqZU', 'acabcbc', 'acbacbcc'], 'acbacbccacbacbcc'], [['aabac', '', 'aabac', 'mHUIYqZU'], 'aacbac'], [['acbacbccacbacbcc', 'acbacbcc'], 'acbacbccaacbacbcc'], [['aabac', '', 'aabac', 'mHUIYqZU'], 'aabaac'], [['acabcbc', 'acbabcbc', 'acbacbcc'], 'acbacbccacbacbcc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'acbacbccaacbacbcc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'acbacbccaaccbacbcc'], [['amHUIYqZUcbc', 'acbc', 'acbacbcc'], 'acbacbccacbacbcc'], [['acabcbc', 'acbacbcc', 'acbacbcc'], 'acbacbccacbacbcc'], [[], 'abcbacbcc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'mHUIYqZU'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'amHUIYqZUcbc', 'abc', 'acbacbccacbacbcc'], 'acbacbccaaccbacbcc'], [['acbacbccacbcacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'acbacbccaaccbacbcc'], [['acbacbccacbcacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'acbacbccaaccacbacbccaaccbacbccbacbcc'], [[], 'aacbacacbacbccacbacbcc'], [['acbacbccacbacbcc', 'acbacbcc'], 'acbacbccaacbaccc'], [[], 'accbc'], [[], 'acbacbccacbcacbcc'], [['aabac', '', 'aabac', 'mHUIYqZU'], 'aacb'], [['', 'aabac', 'mHUIYqZU'], 'aabaac'], [['aabac', 'abc', 'aabac', 'mHUIYqZU'], 'aabaac'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'mHUIYqZU'], [['acbaccbcc'], 'acbacbccaacbacbcc'], [['acbacbccacbacbcc', 'mHUIYqZU'], 'abcaacb'], [['acabcbc', 'acbacbccaacbacbcc', 'acbacbcc'], 'acbacbccacbacbcc'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac'], 'acbaccbccaacb'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac', 'mHUIYamHUIYqZUcbcqZU'], 'acbaccbccaacb'], [['acabcbc', 'acbacbcc', 'acbacbcc'], 'acbacbccaaccacbacbccaaccbacbccbacbcc'], [['acacbc', 'acbacbcc'], 'acbacbcc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'mHUIZU'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac', 'mHUIYamHUIYqZUcbcqZU'], 'aacbb'], [['acabcbc', 'acbabcbc', 'acbacbcc'], 'acbacbccacbacacbacbccaacbacbccbcc'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac', 'mHUIYamHUIYqZUcbcqZU'], 'mHUIYamHUIYqZUcbcqZU'], [['acbacbccacbacbcc', 'amHUIYqZUcbc', 'acbc', 'acbacbcc'], 'acbacbccacbacbcc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'acbacbccaaccbacbaacbacacbacbccacbacbcccc'], [[], 'acbcbacbcc'], [['acbacbccaaccacbacbccaaccbacbccbacbcc', 'acabcbc', 'acbabcbc', 'acbacbcc'], 'acbacbccacbacacbacbccaacbacbccbcc'], [['aabac', '', 'mHUIYqZU'], 'aacbac'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], ''], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc'], 'mHUIYmHUIYqZUqZU'], [['acbacbccacbcacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc', 'acbacbcc'], 'acbacbccaaccacbacbccaaccbacbccbacbcc'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'mHaacbacacbacbccacbacbccUIYamHUIYqZUcbcqZU', 'aabac', 'mHUIYamHUIYqZUcbcqZU'], 'mHUIYamHUIYqZUcbcqZU'], [['aabac', '', 'aabac', 'mHUIYqZU'], 'acbaccbccaacb'], [['acabcbc', 'acbabcbc', 'acbacbcc', 'acbabcbc'], 'acbacbccacbacacbacbccaacbacbccbcc'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac', 'mHUIYamHUIYqZUcbcqZU'], 'aacbac'], [['aacbabcbcabac', 'aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac', 'mHUIYamHUIYqZUcbcqZU'], 'mHUIYqZU'], [['aabac', '', 'mHUIYqZU'], 'aabaacbbaac'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbc', 'aacbacacbacbccacbacbcc', 'acbacbcc'], 'mHUIYqZU'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'amHUIYqZUcbc', 'acbcbacbcc', 'abc', 'acbacbccacbacbcc'], 'acbacbccaaccbacbcc'], [['aabac', '', 'aabac', 'mHUIYqZU'], 'acbc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbcabcaacbcacbacbcc'], 'acbacbccaaccbacbaacbacacbacbccacbacbcccc'], [['acabcbc', 'acbabcbc', 'acbacbcc'], 'acbaccbccaacb'], [['acbacbccacbacbcc', 'acbacbcc'], 'acbacbccaacba'], [['acabcbc', 'acbabcbc', 'acbacbcc', 'acabcbc'], 'acbaccbccaacb'], [['acbacbccacbacbcc', 'mHUIYqZU'], 'amHUIZUbcaacb'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'abcaacb', 'mHUIYamHUIYqZUcbcqZU'], 'mHUIYamHUIYqZUcbcqZU'], [['acbacbccaaccacbacbccaaccbacbccbacbcc', 'acabcbc', 'acbabcbc', 'acbacbcc'], 'acbacbccacbacacbacbacbccaaccacbacbccaaccbacbccbacbccacbccaacbacbccbcc'], [['aabac', '', 'mHUIZU', 'aabac', 'mHUIYqZU'], 'aabaac'], [['acbacbccacbacbcc', 'amHUIYqZUcbc', 'acbc', 'acbacbcc'], 'acbacbcccacbacbcc'], [['acbacbccacbcacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc', 'acbacbccacbcacbcc'], 'acbacbccaaccbacbcc'], [['aabac', '', 'aabac', 'mHUIYqZU'], 'aaabaac'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'aacbacacbacbccacbacbcc'], 'abc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'amHUIYqZUcbc'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac', 'mHUIYamHUIYqZUcbcqZU'], 'acbaccbabcbacbccccaacb'], [['aabac', 'aaac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac', 'mHUIYamHUIYqZUcbcqZU'], 'aacbac'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac', 'mHUIYamHUIYqZUcbcqZU', 'aabac'], 'acbaccbabcbacbccccaacb'], [['acabcbc', 'acbacbcc', 'acbacbcc', 'acbacbcc'], 'amHUIYqZUcbc'], [['aabaacbacbccacbcacbccc', 'mHUaacbacacbacbccacbacbcIYqZU', '', 'mHUIZU', 'aabac', 'mHUIYqZU'], 'acbacbccaacbaccc'], [['aabac', '', 'mHUIaacbabcbcabacYqZU'], 'aacbac'], [['acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbacbccacbacbcc'], 'acbacbccaaccbacbaacbacacbacbccacbacbcccc'], [['acbacbccaaccacbacbccaaccbacbccbacbcc', 'acabcbc', 'acbabcbc', 'acbacbcc'], 'acbacbccacbacacbacbacbccaaccacbacbccaaccbacbcccbacbccacbccaacbacbccbcc'], [['aabac', 'acbacbcc'], 'acbacbcc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'aacbacacbacbccacbacbcc'], 'aabc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbccacc', 'acbacbcc', 'acbacbccacbacbcc'], 'mHUIYqZU'], [['aabac', '', 'aabac', 'mHUIYqZU'], 'aacbacabcbcac'], [['acbacbccacbacacbacbccaacbacbccbcc', 'acbacbccaaccbacbcc'], 'aabaacbbaac'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'aacbacacbacbccacbacbcc'], 'abbc'], [['acbacbccacbcacbcc', 'acbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'aacbacacbacbccacbacbcc'], 'a'], [['accbc', 'aabac', '', 'aabac', 'mHUIYqZU'], 'aacb'], [['acbacbccaaccacbacbccaaccbacbccbacbcc', 'acabcbc', 'acbabcbc'], 'acbacbccacbacacbacbacbccaaccacbacbccaaccbacbcccbacbccacbccaacbacbccbcc'], [['aabac', '', 'mHUIZU', 'aabac', 'mHUIYqZU'], 'acbacbcccacbacbcc'], [['acbacbccacbcacbcc', 'aacbbacbacbccacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc', 'acbaccbcc', 'acbacbccacbacbcc'], 'amHUIYqZUcbc'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'abcaacb', 'mHUIYamHUIYqZUcbcqZU'], 'mHUIYamHUIYqZmUcbcqZU'], [[], 'aacbbacbacbccacbacbcc'], [['acbacbccacbcacbcc', 'acbacbcacbaccbccaacbcacbacbcc', 'aacbacacbacbccacbacbcc', 'acbacbcc'], 'mHUIYmHUIYqZUqZU'], [['aabac', '', 'mHUIYqZU'], 'aabaacbaac'], [['acabcbc', 'acbabccbc', 'acbacbcc'], 'acbacbccacbacacbacbccaacbacbccbcc'], [[], 'acaabaacbbaacbc'], [['acbacbccacbacbcc', 'mHUIYqZU', 'mHUIYqZU'], 'amHUIZUbcaacb'], [['aabac', 'aabac', 'mHUIYqZU', 'mHUIYamHUIYqZUcbcqZU', 'aabac', 'aabac', 'mHUIYamHUIYqZUcbcqZU'], 'acbacbcabcaacbcacbacbcc']]
results = [True, False, True, False, False, False, False, True, False, False, False, True, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, True, True, False, False, False, False, True, False, False, True, False, False, False, True, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(find_substring(*inp), exp, 0)
