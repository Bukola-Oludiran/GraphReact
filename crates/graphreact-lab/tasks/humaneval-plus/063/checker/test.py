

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
    exact_match = out == exp

    if atol == 0 and is_floats(exp):
        atol = 1e-6
    if not exact_match and atol != 0:
        assert np.allclose(out, exp, rtol=1e-07, atol=atol)
    else:
        assert exact_match


def check(candidate):
    inputs = [[2], [1], [5], [8], [10], [12], [14], [20], [0], [15], [23], [21], [25], [13], [19], [57], [22], [24], [56], [18], [False], [True], [58], [11], [26], [60], [4], [59], [16], [27], [28], [3], [17], [61], [62], [29], [30], [31], [32], [48], [47], [46], [55], [49], [50], [51], [52], [53], [54], [33], [73], [34], [63], [45], [72], [98], [100], [97], [71], [43], [9], [35], [44], [99], [102]]
    results = [1, 0, 4, 24, 81, 274, 927, 35890, 0, 1705, 223317, 66012, 755476, 504, 19513, 222332455004452, 121415, 410744, 120879712950776, 10609, 0, 0, 408933139743937, 149, 1389537, 1383410902447554, 2, 752145307699165, 3136, 2555757, 4700770, 1, 5768, 2544489349890656, 4680045560037375, 8646064, 15902591, 29249425, 53798080, 922906855808, 501774317241, 272809183135, 65720971788709, 1697490356184, 3122171529233, 5742568741225, 10562230626642, 19426970897100, 35731770264967, 98950096, 3814116544533214284, 181997601, 8607945812375585, 148323355432, 2073693258389777176, 15762679542071167858843489, 53324762928098149064722658, 8569995677610263592944752, 1127444240280152749, 43844049029, 44, 334745777, 80641778674, 28992087708416717612934417, 180396380815100901214157639]
    for i, (inp, exp) in enumerate(zip(inputs, results)):
        assertion(candidate(*inp), exp, 0)


check(fibfib)
