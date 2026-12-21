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


inputs = [[['green', 'orange', 'black', 'white'], 'blue'], [[1, 2, 3, 4], 7], [['green', 'green', 'green', 'green'], 'green'], [[], 'red'], [['a', 'a', 'a', 'a', 'a'], 'a'], [[], 'green'], [[], []], [[], 'a'], [['a', 'a', 'a', 'a', 'a'], 'reda'], [[], 'reda'], [['a', '', 'a', 'a', 'a'], 'a'], [[], 'gren'], [['a', '', 'a', 'a', 'a'], 'ared'], [['a', '', 'a', 'green', 'a', 'a'], 'ared'], [[], 'ared'], [['a', '', 'a', 'redaa', 'green', 'a', 'a'], 'red'], [['a', '', 'a', 'a', 'a', 'a'], 'ared'], [['a', '', 'a', 'a', 'a'], 'aredd'], [['a', '', 'a', 'a', 'a'], 'gren'], [[], ['IMSzNXr']], [[], [False, True, True, False, True, False, True, True, False]], [[], ['red', 'HwtScMmS', 'jjtLKAcXm']], [['a', '', 'a', 'redaa', 'green', 'a', 'a'], 'aa'], [['a', 'a', 'areda', 'a', 'a', 'a'], 'a'], [['a', 'a', 'a', 'a', 'a'], 'gren'], [['a', 'a', 'a', 'a', 'a', 'a', 'a'], 'gren'], [['', 'a'], 'red'], [['a', 'a', 'a', 'a', 'a'], 'HwtScMmS'], [[], 'gaan'], [['a', 'a', ''], 'gren'], [['a', '', 'a', 'a', 'a'], 'reda'], [['a', 'a', ''], 'gregren'], [['a', 'aa', 'a', 'a', 'a'], 'reda'], [[], ['red', 'HwtScMmS', 'jjtLKaredaAcXm']], [['a', 'a', 'a', 'a', 'a', 'a'], 'a'], [['a', 'a', 'areda', 'a', 'a', 'a'], 'gregren'], [['red', '', 'CeR'], 'reda'], [['a', '', 'a', 'green', 'a', 'a'], 'areed'], [['a', 'a', 'a', 'jjtLKAcXm', 'a', 'a', 'a'], 'gren'], [['', 'a', 'a', 'a', 'a'], 'gaan'], [[], ''], [[], [[56.04013492061608, 22.809175570261317, -19.209978650818854], -9.19614909867073, ['CeR', 'aa', 'reda', 'cX', 'sqkDTbEWNY', 'gaan', 'aa', 'reda'], 'reda', -9.19614909867073]], [['red', '', 'CeR'], 'rda'], [['a', '', 'a', 'redaa', 'green', 'a', 'a'], 'rd'], [['red', 'gregren', '', 'CeR'], 'rda'], [[], [-8.3015872751577, -1.6872782556751815, -37.057532027723326, 56.04013492061608, 22.809175570261317]], [[], 'gregren'], [[], [-8.3015872751577, -1.6872782556751815, -37.057532027723326, 56.04013492061608, 22.809175570261317, -37.057532027723326]], [[], [-8.3015872751577, -1.6872782556751815, -37.057532027723326, 56.04013492061608, 22.809175570261317, 22.809175570261317]], [['red', 'IMSzNXr', 'gregren', 'CeRHwtScMmS'], 'red'], [['aredaa', '', 'a', 'a', 'a'], 'green'], [['red', 'gregren', 'CeRHwtScMmS'], 'red'], [['a', 'a', 'a', 'a', 'a', 'a', 'a'], 'sqkDTbEWNY'], [['a', '', 'a', 'redaa', 'a', 'a'], 'red'], [['Zwm', 'iAz', 'IEnmyrIGhY', 'EKrcuFaZ'], 'green'], [['a', '', 'a', 'redaa', 'areedgreen', 'a', 'a'], 'aa'], [['a', 'a', 'redaaa', 'a', 'a'], 'HwtScMmS'], [['a', '', 'a', 'a', 'a', 'a'], 'ard'], [['red', 'gregren', 'CEKrcuFaZwtScMmS'], 'red'], [['a', 'a', 'a', 'a'], 'a'], [[], ['rd', 'mlOBNlC', '', 'Zwm', 'gregren', 'Zwm']], [['a', 'a', 'a', 'iAz', 'a', 'a', 'aa', 'a'], 'sqkDTbEWNY'], [[], [-8.3015872751577, -1.6872782556751815, -37.057532027723326, 56.04013492061608, 22.809175570261317, -8.3015872751577]], [['a', 'a', 'redaaa', 'a', 'a'], 'areed'], [['Zwm', 'IEnmyrIGhY', 'EKrcuFaZ'], 'green'], [['a', 'a', 'a', 'a'], 'jjtLKaredaAcXm'], [['a', '', 'a', 'a', 'a', 'a', ''], 'ard'], [[], [-19.209978650818854, -37.057532027723326, 87.86645974977819, 32.00129666267674, -1.606104157903161, -82.74767724499756, -93.4885457411899, -19.209978650818854, 56.04013492061608]], [['a', 'a', 'areda', 'a', 'a', 'a'], 'rdegren'], [['a', 'a', 'HwtScMmS'], 'gregren'], [['a', 'a', 'areda', 'a', 'a'], 'gregren'], [['a', '', 'a', 'redaa', 'green', 'a', 'a', 'a'], 'rd'], [[], ['IMSzNXr', 'IMSzNXr']], [['areed', '', 'a', 'redaa', 'a'], 'jjtLKaredaAcXma'], [['aredaa', '', 'CeR', 'CeR'], 'rda'], [[], [-14, 78, False, True, False, -17, False, -99, True, -79]], [[], [[56.04013492061608, 22.809175570261317, -19.209978650818854, -19.209978650818854], [56.04013492061608, 22.809175570261317, -19.209978650818854, -19.209978650818854], -9.19614909867073, 'reda', -9.19614909867073]], [['red', '', 'CeR'], 'red'], [['', 'jjtLKAcXm', 'aa'], 'red'], [['red', '', 'CeR', ''], 'red'], [['a', '', 'a', 'redaa', 'a', 'a'], 'IMSzNXr'], [['a', '', 'aa', 'a', 'a', 'a'], 'ard'], [['Z', 'red', 'Utyz', 'cAvkmuMOrX', 'TaK'], 'green'], [['cX', '', 'a'], 'mlOBNlC'], [['a', '', 'a', 'redaa', 'green', 'a', 'a', 'a', 'a'], 'rd'], [[], 'ggreen'], [['a', 'a', 'a'], 'jjtLKaredaAcXm'], [['red', 'IMSzNXr', 'gregren', 'CeRHwtScMmS'], 'dred'], [['Zwm', 'iAz', 'IEnmyrIGhY', 'EKrcuFaZ'], 'gereen'], [['a', 'a', 'a', 'a'], 'jjtLKaredaAcXmIMSzNXr'], [['a', 'a', 'a', 'a', 'a', 'a', 'a'], 'areda'], [[], 'redea'], [[], ['rXziNV', 'gySc', 'gyScc']], [['a', 'a', 'a', 'a', 'a'], 'jjtLKaredaAcXmIMSzNXr'], [['red', 'gregren', 'CEKrcuFaZwtScMmS'], 'redggreena'], [['red', 'IMSzNXr', 'gregren', 'CeRHwtScMmS'], 'aa'], [['areed', '', 'a', 'redaa', 'a', 'a'], 'jjtLKaredaAcXma'], [['a', '', 'a', 'redaa', 'green', 'a', 'a'], 'iAz'], [['red', 'IMSzNXr', 'gereen', 'CeRHwtScMmS'], 'red'], [['a', '', 'aa', 'Z', 'a', 'a'], 'cX'], [['a', 'ajjtLKaredaAcXma', '', 'a', 'a', 'a'], 'gren'], [['IMSzNXr', 'gregren', 'CeRHwtScMmS'], 'dred'], [['a', '', 'a', 'a', 'a'], 'IEnmyrIGhY'], [['a', '', 'a', 'a', 'a'], 'areed'], [['a', 'a', 'areda', 'a', 'a'], 'grnegren'], [['a', 'a', 'a', 'redaaa', 'a', 'a'], 'areed']]
results = [False, False, True, True, True, True, True, True, False, True, False, True, False, False, True, False, False, False, False, True, True, True, False, False, False, False, False, False, True, False, False, False, False, True, True, False, False, False, False, False, True, True, False, False, False, True, True, True, True, False, False, False, False, False, False, False, False, False, False, True, True, False, True, False, False, False, False, True, False, False, False, False, True, False, False, True, True, False, False, False, False, False, False, False, False, True, False, False, False, False, False, True, True, False, False, False, False, False, False, False, False, False, False, False, False, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(check_element(*inp), exp, 0)
