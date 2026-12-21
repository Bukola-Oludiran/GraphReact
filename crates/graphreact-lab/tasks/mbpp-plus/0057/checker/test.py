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


inputs = [[[1, 2, 3]], [[4, 5, 6, 1]], [[1, 2, 3, 9]], [[9, 3, 2, 1]], [[9, 8, 7, 6, 5, 4, 3, 2, 1]], [[9, 9, 3, 2, 2, 1]], [[9, 9, 3, 2, 2, 1, 1]], [[9, 8, 7, 6, 5, 4, 3, 3, 2, 1]], [[9, 8, 8, 7, 7, 6, 6, 5, 3, 3, 2]], [[9, 3, 3, 2, 1]], [[9, 3, 3, 3, 2, 1]], [[9, 3, 3, 3, 2, 2, 1]], [[9, 8, 7, 6, 5, 4, 3, 2, 2, 1]], [[9, 3, 2, 2, 1]], [[9, 9, 9, 3, 2, 2, 1]], [[9, 4, 3, 2, 1]], [[9, 5, 3, 2, 1]], [[9, 3, 2, 2, 2, 1]], [[9, 9, 9, 3, 2, 2, 1, 1]], [[9, 5, 2, 1]], [[9, 3, 2, 2, 2, 2, 1]], [[9, 9, 3, 3, 3, 2, 2, 1]], [[9, 8, 7, 6, 5, 4, 4, 3, 2, 1]], [[9, 4, 3, 2, 2, 2, 1]], [[9, 9, 9, 3, 2, 2, 1, 1, 1, 1]], [[9, 8, 7, 6, 5, 4, 4, 4, 3, 2, 1]], [[9, 9, 3, 2, 1]], [[9, 9, 3, 2, 2, 2]], [[9, 9, 9, 3, 2, 2, 2]], [[9, 8, 7, 6, 5, 5, 4, 2, 1]], [[9, 5, 5, 2, 1]], [[9, 9, 3, 3, 3, 3, 2, 2, 1]], [[9, 4, 3, 2, 2, 1, 1]], [[9, 4, 3, 3, 2]], [[9, 9, 3, 2, 2, 1, 1, 1]], [[9, 9, 3, 2, 2]], [[9, 8, 7, 6, 5, 4, 3, 3, 1]], [[9, 9, 9, 3, 2, 2]], [[9, 9, 7, 2, 1]], [[9, 4, 4, 3, 2, 1]], [[9, 9, 7, 3, 2, 2]], [[9, 6, 3, 2, 1, 1]], [[9, 3, 3, 3, 2, 1, 1]], [[9, 4, 3, 2, 1, 1]], [[9, 6, 3, 2, 2, 1, 1]], [[8, 7, 7, 6, 5, 4, 3, 2, 2, 1]], [[6, 5, 3, 2, 1, 1]], [[9, 6, 3, 2, 2, 2, 1, 1]], [[9, 9, 3, 3, 3, 3, 2, 2, 1, 1]], [[9, 9, 9, 3, 2, 2, 2, 2]], [[9, 9, 3, 3, 2]], [[9, 5, 3, 2, 2, 1]], [[9, 9, 5, 2, 1]], [[9, 9, 3, 3, 2, 1]], [[9, 5, 2, 2]], [[9, 9, 4, 4, 2, 2, 1]], [[9, 9, 1]], [[9, 3, 3, 2, 2, 2, 1]], [[9, 4, 3, 3, 2, 0]], [[9, 8, 7, 6, 6, 5, 3, 3, 2]], [[9, 5, 5, 2, 1, 1, 1, 1]], [[9, 9, 2, 0]], [[9, 8, 6, 5, 4, 3, 2, 1]], [[6, 5, 3, 2, 2, 1, 1]], [[9, 9, 7, 7, 2, 1]], [[6, 5, 3, 3, 2, 2, 2, 1]], [[9, 3, 3, 2, 2, 1]], [[9, 3, 3, 2, 2, 2, 2, 1]], [[9, 3, 3, 2, 2, 2]], [[9, 9, 9, 3, 2, 2, 1, 1, 1]], [[9, 6, 5, 4, 3, 2, 1]], [[9, 6, 3, 2, 1, 1, 0]], [[9, 8, 7, 6, 5, 4, 4, 3, 3, 2, 1]], [[9, 9, 3, 3, 2, 2, 1, 1, 1]], [[9, 6, 3, 2, 2, 1, 1, 1]], [[9, 8, 7, 6, 5, 4, 4, 3, 2, 1, 1]], [[9, 4, 3, 3, 1, 1]], [[6, 4, 3, 2, 2, 1, 1, 1]], [[9, 5, 4, 3, 2, 2, 1, 1]], [[9, 8, 7, 5, 5, 4, 2, 1]], [[8, 7, 7, 6, 5, 4, 2, 2, 1]], [[9, 9, 3, 3, 2, 2, 1]], [[9, 9, 7, 3, 2, 2, 1, 1]], [[9, 9, 3, 3, 3, 3, 3, 2, 2, 1, 1]], [[9, 6, 3, 1, 1, 0]], [[9, 8, 7, 7, 6, 5, 4, 3, 2, 2, 1]], [[9, 9, 9, 3, 3, 2, 2]], [[9, 5, 5, 2]], [[9, 9, 9, 9, 3, 3, 2, 2, 1, 1, 1]], [[9, 9, 9, 3, 2, 2, 2, 1, 1, 1]], [[9, 8, 7, 6, 5, 4, 3, 3, 3, 2, 1]], [[9, 9, 3, 3, 3, 3, 2, 1, 1]], [[8, 7, 7, 6, 5, 5, 4, 2, 2, 1]], [[9, 9, 3, 3, 2, 2, 1, 1, 1, 1]], [[9, 6, 5, 2, 1]]]
results = [321, 6541, 9321, 9321, 987654321, 993221, 9932211, 9876543321, 98877665332, 93321, 933321, 9333221, 9876543221, 93221, 9993221, 94321, 95321, 932221, 99932211, 9521, 9322221, 99333221, 9876544321, 9432221, 9993221111, 98765444321, 99321, 993222, 9993222, 987655421, 95521, 993333221, 9432211, 94332, 99322111, 99322, 987654331, 999322, 99721, 944321, 997322, 963211, 9333211, 943211, 9632211, 8776543221, 653211, 96322211, 9933332211, 99932222, 99332, 953221, 99521, 993321, 9522, 9944221, 991, 9332221, 943320, 987665332, 95521111, 9920, 98654321, 6532211, 997721, 65332221, 933221, 93322221, 933222, 999322111, 9654321, 9632110, 98765443321, 993322111, 96322111, 98765443211, 943311, 64322111, 95432211, 98755421, 877654221, 9933221, 99732211, 99333332211, 963110, 98776543221, 9993322, 9552, 99993322111, 9993222111, 98765433321, 993333211, 8776554221, 9933221111, 96521]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(find_Max_Num(*inp), exp, 0)
